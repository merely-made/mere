use std::collections::{BTreeMap, BTreeSet, HashMap};

use quadstore::{Quad, TermId};

use super::vocabulary::{Role, Vocabulary};
use super::{Cause, Contradiction, Regime, Run, without_language};
use crate::dataset::{Kind, external_quad};
use crate::query::{Limit, QueryError};
use crate::values::{Datatypes, Reading, Value};

/// Those found before the end, and how it ended.
pub(super) fn find(run: &Run<'_>) -> (Vec<Contradiction>, Result<(), QueryError>) {
    let mut search = Search {
        run,
        found: Vec::new(),
        clashes: HashMap::new(),
    };
    let end = search.all();
    (search.found, end)
}

struct Search<'a> {
    run: &'a Run<'a>,
    found: Vec<Contradiction>,
    /// The sorted rows of each contradiction in what is said of properties and classes, by the first of them.
    clashes: HashMap<Quad, Vec<Vec<Quad>>>,
}

impl<'a> Search<'a> {
    fn all(&mut self) -> Result<(), QueryError> {
        if !self.run.datatypes.is_empty() {
            self.ill_typed()?;
        }
        if self.run.regime == Regime::Simple || !self.names_a_datatype() {
            return Ok(());
        }
        let vocabulary = Vocabulary::close(self.run)?;
        for (cause, rows) in vocabulary.clashes(self.run)? {
            if self.give(cause, &rows)? {
                let first = *rows.first().expect("RDF does not contradict itself");
                self.clashes.entry(first).or_default().push(rows);
            }
        }
        let mut things = Things::new(self.run);
        let mut roles = Vec::new();
        for (role, datatypes) in vocabulary.roles() {
            let is_open = match role {
                Role::Thing(_) | Role::Member(_) | Role::Subject(_) => true,
                Role::Object(_) => self.literals(&vocabulary, role, &mut things)?,
            };
            if is_open {
                roles.push((role, datatypes));
                things.possible = things.possible.and(datatypes);
            }
        }
        if !things.possible.share_a_value() {
            things.read(&roles)?;
            self.things(&vocabulary, &roles, &things)?;
        }
        Ok(())
    }

    /// Does not, if the sorted rows hold a contradiction that is known already.
    fn give(&mut self, cause: Cause, rows: &[Quad]) -> Result<bool, QueryError> {
        if self.has_clash(rows) {
            return Ok(false);
        }
        if let Some(most) = self.run.bounds.limits.rows
            && self.found.len() >= most
        {
            return Err(QueryError::Limited(Limit::Rows(most)));
        }
        let statements = rows
            .iter()
            .map(|row| external_quad(row, |id| self.run.term(id)));
        let statements = statements.collect();
        self.found.push(Contradiction { cause, statements });
        Ok(true)
    }

    fn has_clash(&self, rows: &[Quad]) -> bool {
        let mut clashes = rows
            .iter()
            .filter_map(|row| self.clashes.get(row))
            .flatten();
        clashes.any(|clash| clash.iter().all(|row| rows.binary_search(row).is_ok()))
    }

    /// Finds the literals that stand for nothing, also as parts of triple terms.
    fn ill_typed(&mut self) -> Result<(), QueryError> {
        // The parts of a triple term have smaller numbers than itself.
        let mut broken = BTreeMap::new();
        for number in 1..=self.run.dataset.terms.len() as u32 {
            self.run.check()?;
            let id = TermId::from_u32(number).expect("numbers begin at 1");
            let kept = self.run.kept(id);
            if kept.kind == Kind::Triple {
                let parts = kept.parts().into_iter().filter_map(TermId::from_u32);
                let literal = parts.filter_map(|part| broken.get(&part).copied()).next();
                broken.extend(literal.map(|literal| (id, literal)));
            } else if let Some(literal) = without_language(&kept)
                && self.run.datatypes.read(literal) == Reading::IllTyped
            {
                broken.insert(id, id);
            }
        }
        for (id, literal) in broken {
            for row in self.run.rows(None, None, Some(id)) {
                self.run.check()?;
                self.give(Cause::IllTyped(self.run.literal(literal)), &[row])?;
            }
        }
        Ok(())
    }

    /// Without a statement that has a datatype as its object, a datatype has nothing but its values, and perhaps itself.
    fn names_a_datatype(&self) -> bool {
        self.run.datatypes.iter().any(|datatype| {
            let id = self.run.dataset.terms.lookup(datatype.iri());
            id.is_some_and(|id| self.run.rows(None, None, Some(id)).next().is_some())
        })
    }

    /// Finds the literals that have to be in a datatype and are not. Whether anything else has the role too.
    fn literals(
        &mut self,
        vocabulary: &Vocabulary,
        role: Role,
        things: &mut Things<'_>,
    ) -> Result<bool, QueryError> {
        let reasons = vocabulary.reasons(role);
        let mut is_open = false;
        // The rows of a predicate are sorted by their objects.
        let mut right = None;
        for row in role.rows(self.run, None) {
            self.run.check()?;
            if right == Some(row.object) {
                continue;
            }
            right = Some(row.object);
            match self.run.reading(row.object) {
                Reading::Value(value) => {
                    let wrong = reasons.iter().filter(|(datatype, _)| !datatype.has(&value));
                    for (datatype, reasons) in wrong {
                        right = None;
                        let cause = Cause::NotOfDatatype {
                            literal: self.run.literal(row.object),
                            datatype: *datatype,
                        };
                        self.give(cause, &with(reasons, [row]))?;
                    }
                },
                Reading::IllTyped => {},
                Reading::Unknown => {
                    is_open = true;
                    let own = self.run.own_datatypes(row.object);
                    things.possible = things.possible.and(own);
                },
            }
        }
        Ok(is_open)
    }

    fn things(
        &mut self,
        vocabulary: &Vocabulary,
        roles: &[(Role, Datatypes)],
        things: &Things<'_>,
    ) -> Result<(), QueryError> {
        let clash = |(_, datatypes): &(_, &Datatypes)| !datatypes.share_a_value();
        let mut found: Vec<_> = things.datatypes.iter().filter(clash).collect();
        found.sort_unstable_by_key(|(id, _)| **id);
        for (&id, datatypes) in found {
            self.run.check()?;
            let datatypes = datatypes.without_a_common_value();
            let own = self.run.own_datatypes(id);
            let rows = datatypes.iter().filter(|one| !own.contains(*one));
            let rows = rows.into_iter().try_fold(Vec::new(), |rows, datatype| {
                let having = roles.iter().filter(|(_, its)| its.contains(datatype));
                let reasons = having.filter_map(|(role, _)| {
                    let row = things.row(id, *role)?;
                    Some(with(&vocabulary.rows_for(*role, datatype), row))
                });
                // Any will do, but for one that holds a contradiction that is known already.
                reasons
                    .map(|reasons| with(&rows, reasons))
                    .find(|rows| !self.has_clash(rows))
            });
            if let Some(rows) = rows {
                let thing = self.run.term(id);
                self.give(Cause::NothingInCommon { thing, datatypes }, &rows)?;
            }
        }
        Ok(())
    }
}

/// The datatypes of the things that have no known value.
struct Things<'a> {
    run: &'a Run<'a>,
    /// All of them together. If these have a value in common, nothing has to be read.
    possible: Datatypes,
    datatypes: HashMap<TermId, Datatypes>,
    /// Triple terms stand for the same thing if their parts do. Only the first of them has datatypes here.
    triples: HashMap<[TermId; 3], TermId>,
    values: HashMap<Value, TermId>,
    same: HashMap<TermId, BTreeSet<TermId>>,
}

impl<'a> Things<'a> {
    fn new(run: &'a Run<'a>) -> Self {
        Self {
            run,
            possible: Datatypes::NONE,
            datatypes: HashMap::new(),
            triples: HashMap::new(),
            values: HashMap::new(),
            same: HashMap::new(),
        }
    }

    fn read(&mut self, roles: &[(Role, Datatypes)]) -> Result<(), QueryError> {
        for (role, datatypes) in roles {
            if let Role::Thing(id) = role {
                self.put(*id, *datatypes);
            }
            for row in role.rows(self.run, None) {
                self.run.check()?;
                self.run.room(self.datatypes.len(), 32)?;
                self.put(role.of(&row), *datatypes);
            }
        }
        Ok(())
    }

    fn put(&mut self, id: TermId, datatypes: Datatypes) {
        if self.run.reading(id) != Reading::Unknown {
            return;
        }
        let first = self.first(id);
        if first != id {
            self.same.entry(first).or_default().insert(id);
        }
        let known = self.datatypes.entry(first);
        let known = known.or_insert_with(|| self.run.own_datatypes(id));
        *known = known.and(datatypes);
    }

    /// The first term that stands for the same.
    fn first(&mut self, id: TermId) -> TermId {
        let run = self.run;
        let kept = run.kept(id);
        if kept.kind == Kind::Triple {
            let parts = kept.parts().map(|part| {
                let part = TermId::from_u32(part).expect("a part is a term");
                self.first(part)
            });
            return *self.triples.entry(parts).or_insert(id);
        }
        match run.reading(id) {
            Reading::Value(value) => *self.values.entry(value).or_insert(id),
            Reading::IllTyped | Reading::Unknown => id,
        }
    }

    /// Whether a thing has a role, and the first row that gives it this role, if one is needed.
    fn row(&self, id: TermId, role: Role) -> Option<Option<Quad>> {
        let same = self.same.get(&id).into_iter().flatten().copied();
        let mut same = same.chain([id]);
        match role {
            Role::Thing(thing) => same.any(|id| id == thing).then_some(None),
            _ => same
                .find_map(|id| role.rows(self.run, Some(id)).next())
                .map(Some),
        }
    }
}

fn with(rows: &[Quad], more: impl IntoIterator<Item = Quad>) -> Vec<Quad> {
    let mut rows = rows.to_vec();
    rows.extend(more);
    rows.sort_unstable();
    rows.dedup();
    rows
}
