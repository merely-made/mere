use std::collections::BTreeMap;

use eidetic::pack::{LensBody, Term, TermKind};
use uuid::Uuid;

use super::load::{Diagnostic, Limits, LoadRefusal};
use super::pack::DecodedPack;
use crate::model::GraphStratum;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TermId(pub u32);

pub trait Observed: Sized + Copy {
    const AXIS: &'static str;
    fn from_iri(iri: &str) -> Option<Self>;
}

macro_rules! observed {
    ($(#[$m:meta])* $name:ident = $axis:literal { $($(#[$vm:meta])* $variant:ident = $iri:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $name { $($(#[$vm])* $variant),+ }
        impl Observed for $name {
            const AXIS: &'static str = $axis;
            fn from_iri(iri: &str) -> Option<Self> {
                match iri { $($iri => Some(Self::$variant),)+ _ => None }
            }
        }
    };
}

const STRATUM_RESOURCE: &str = "https://mere.computer/ns/stratum#resource";
const STRATUM_SURFACE: &str = "https://mere.computer/ns/stratum#surface";

impl Observed for GraphStratum {
    const AXIS: &'static str = "https://mere.computer/ns/axis#stratum";
    fn from_iri(iri: &str) -> Option<Self> {
        match iri {
            STRATUM_RESOURCE => Some(Self::Resource),
            STRATUM_SURFACE => Some(Self::Surface),
            _ => None,
        }
    }
}

impl GraphStratum {
    pub fn iri(self) -> &'static str {
        match self {
            Self::Resource => STRATUM_RESOURCE,
            Self::Surface => STRATUM_SURFACE,
        }
    }
}

observed!(
    Durability = "https://mere.computer/ns/axis#durability" {
        RetainedUntilCompaction = "https://mere.computer/ns/durability#retained-until-compaction",
        Session = "https://mere.computer/ns/durability#session",
    }
);
observed!(
    Retractability = "https://mere.computer/ns/axis#retractability" {
        Asserter = "https://mere.computer/ns/retractability#asserter",
    }
);
observed!(
    Projectability = "https://mere.computer/ns/axis#projectability" {
        Projectable = "https://mere.computer/ns/projectability#projectable",
        NotProjectable = "https://mere.computer/ns/projectability#not-projectable",
    }
);
observed!(
    Force = "https://mere.computer/ns/axis#force" {
        None = "https://mere.computer/ns/force#none",
    }
);
observed!(
    Symmetry = "https://mere.computer/ns/axis#symmetry" {
        Directed = "https://mere.computer/ns/symmetry#directed",
        Symmetric = "https://mere.computer/ns/symmetry#symmetric",
    }
);
observed!(
    PresentationClass = "https://mere.computer/ns/axis#presentation" {
        Generic = "https://mere.computer/ns/presentation#generic",
    }
);
observed!(
    Derivation = "https://mere.computer/ns/axis#derivation" {
        NotDerived = "https://mere.computer/ns/derivation#not-derived",
        Derived = "https://mere.computer/ns/derivation#derived",
    }
);

pub const OBSERVED_AXES: [&str; 8] = [
    GraphStratum::AXIS,
    Durability::AXIS,
    Retractability::AXIS,
    Projectability::AXIS,
    Force::AXIS,
    Symmetry::AXIS,
    PresentationClass::AXIS,
    Derivation::AXIS,
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AxisRow {
    pub stratum: GraphStratum,
    pub durability: Durability,
    pub retractability: Retractability,
    pub projectability: Projectability,
    pub force: Force,
    pub symmetry: Symmetry,
    pub presentation: PresentationClass,
    pub derivation: Derivation,
    pub declared: BTreeMap<String, Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TermEntry {
    pub iri: String,
    pub uuid: Uuid,
    pub kind: TermKind,
    pub family: Option<String>,
    pub family_id: Option<TermId>,
    pub labels: BTreeMap<String, String>,
    pub inverse_labels: BTreeMap<String, String>,
    pub short_labels: BTreeMap<String, String>,
    pub handler: Option<String>,
    pub pack: String,
    pub row: AxisRow,
}

impl TermEntry {
    pub fn display_label(&self, language: &str) -> &str {
        pick_label(&self.labels, language).unwrap_or(&self.iri)
    }

    pub fn display_inverse_label(&self, language: &str) -> Option<&str> {
        pick_label(&self.inverse_labels, language)
    }

    pub fn display_short_label(&self, language: &str) -> &str {
        pick_label(&self.short_labels, language).unwrap_or_else(|| self.display_label(language))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LabelDefaults {
    pub labels: BTreeMap<String, String>,
    pub inverse_labels: BTreeMap<String, String>,
    pub short_labels: BTreeMap<String, String>,
}

impl LabelDefaults {
    fn of(defaults: Option<&eidetic::pack::LabelDefaults>) -> Self {
        let map = |m: Option<&BTreeMap<String, String>>| m.cloned().unwrap_or_default();
        defaults.map_or_else(Self::default, |d| Self {
            labels: map(d.labels.as_ref()),
            inverse_labels: map(d.inverse_labels.as_ref()),
            short_labels: map(d.short_labels.as_ref()),
        })
    }
}

fn pick_label<'a>(labels: &'a BTreeMap<String, String>, language: &str) -> Option<&'a str> {
    let find = |tag: &str| {
        labels
            .iter()
            .find(|(key, text)| key.eq_ignore_ascii_case(tag) && !text.trim().is_empty())
            .map(|(_, label)| label.as_str())
    };
    let mut tag = language;
    while !tag.is_empty() {
        if let Some(label) = find(tag) {
            return Some(label);
        }
        tag = tag.rsplit_once('-').map_or("", |(parent, _)| parent);
    }
    find("en")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TermTable {
    entries: Vec<TermEntry>,
    by_iri: BTreeMap<String, TermId>,
    by_uuid: BTreeMap<Uuid, TermId>,
    defaults: AxisRow,
    label_defaults: LabelDefaults,
}

impl TermTable {
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    pub fn id(&self, iri: &str) -> Option<TermId> {
        self.by_iri.get(iri).copied()
    }
    pub fn get(&self, id: TermId) -> Option<&TermEntry> {
        self.entries.get(id.0 as usize)
    }
    pub fn entry(&self, iri: &str) -> Option<&TermEntry> {
        self.id(iri).and_then(|id| self.get(id))
    }
    pub fn iter(&self) -> impl Iterator<Item = (TermId, &TermEntry)> {
        (0u32..).map(TermId).zip(&self.entries)
    }
    pub fn row(&self, iri: &str) -> &AxisRow {
        self.entry(iri).map_or(&self.defaults, |e| &e.row)
    }
    pub fn stratum(&self, iri: &str) -> GraphStratum {
        self.row(iri).stratum
    }
    pub fn id_of_uuid(&self, uuid: &Uuid) -> Option<TermId> {
        self.by_uuid.get(uuid).copied()
    }
    pub fn family(&self, iri: &str) -> Option<TermId> {
        self.entry(iri).and_then(|e| e.family_id)
    }
    pub fn family_of(&self, id: TermId) -> Option<TermId> {
        self.get(id).and_then(|e| e.family_id)
    }
    pub fn iri(&self, id: TermId) -> Option<&str> {
        self.get(id).map(|e| e.iri.as_str())
    }
    pub fn defaults(&self) -> &AxisRow {
        &self.defaults
    }
    pub fn label_defaults(&self) -> &LabelDefaults {
        &self.label_defaults
    }
    pub fn display_label<'a>(&'a self, iri: &'a str, language: &str) -> &'a str {
        match self.entry(iri) {
            Some(entry) => entry.display_label(language),
            None => pick_label(&self.label_defaults.labels, language).unwrap_or(iri),
        }
    }
    pub fn display_inverse_label(&self, iri: &str, language: &str) -> Option<&str> {
        match self.entry(iri) {
            Some(entry) => entry.display_inverse_label(language),
            None => pick_label(&self.label_defaults.inverse_labels, language),
        }
    }
    pub fn display_short_label<'a>(&'a self, iri: &'a str, language: &str) -> &'a str {
        match self.entry(iri) {
            Some(entry) => entry.display_short_label(language),
            None => pick_label(&self.label_defaults.short_labels, language)
                .unwrap_or_else(|| self.display_label(iri, language)),
        }
    }
}

pub(crate) fn intern(
    packs: &[&DecodedPack],
    lens: &LensBody,
    limits: &Limits,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<TermTable, LoadRefusal> {
    let core = &packs[0];
    let core_defaults = core.vocabulary.as_ref().map(|v| &v.defaults);
    let defaults = default_row(core_defaults, &core.header.id)?;
    let label_defaults = LabelDefaults::of(
        core.vocabulary
            .as_ref()
            .and_then(|v| v.label_defaults.as_ref()),
    );
    let mut winners: Vec<(&Term, &str)> = Vec::new();
    let mut by_iri = BTreeMap::new();
    let mut settled_terms = std::collections::BTreeSet::new();
    for pack in packs {
        let Some(vocabulary) = &pack.vocabulary else {
            continue;
        };
        let id = pack.header.id.as_str();
        if id != core.header.id
            && (!vocabulary.defaults.is_empty() || vocabulary.label_defaults.is_some())
        {
            diagnostics.push(Diagnostic::DefaultsIgnored {
                pack: id.to_string(),
            });
        }
        for term in &vocabulary.terms {
            match by_iri.get(&term.iri).copied() {
                None => {
                    if winners.len() >= limits.max_terms {
                        return Err(LoadRefusal::Limit {
                            limit: "terms",
                            max: limits.max_terms,
                        });
                    }
                    by_iri.insert(term.iri.clone(), TermId(winners.len() as u32));
                    winners.push((term, id));
                },
                Some(TermId(i)) => {
                    let (held, holder) = winners[i as usize];
                    if held == term {
                        continue;
                    }
                    let settled = lens.settle.iter().find(|s| s.term == term.iri);
                    settled_terms.insert(term.iri.as_str());
                    match settled.map(|s| s.pack.as_str()) {
                        Some(p) if p == id => winners[i as usize] = (term, id),
                        Some(p) if p == holder => {},
                        _ => {
                            return Err(LoadRefusal::Overlap {
                                term: term.iri.clone(),
                                packs: [holder.to_string(), id.to_string()],
                            });
                        },
                    }
                },
            }
        }
    }
    for s in &lens.settle {
        if !settled_terms.contains(s.term.as_str()) {
            diagnostics.push(Diagnostic::UnusedSettlement {
                term: s.term.clone(),
                pack: s.pack.clone(),
            });
        }
    }
    let entries: Vec<TermEntry> = winners
        .into_iter()
        .map(|(term, pack)| TermEntry {
            iri: term.iri.clone(),
            uuid: Uuid::new_v5(&Uuid::NAMESPACE_URL, term.iri.as_bytes()),
            kind: term.kind,
            family: term.family.clone(),
            family_id: term.family.as_ref().and_then(|f| by_iri.get(f).copied()),
            labels: labels_or_default(term, |t| Some(&t.labels), &label_defaults.labels),
            inverse_labels: labels_or_default(
                term,
                |t| t.inverse_labels.as_ref(),
                &label_defaults.inverse_labels,
            ),
            short_labels: labels_or_default(
                term,
                |t| t.short_labels.as_ref(),
                &label_defaults.short_labels,
            ),
            handler: term.handler.clone(),
            pack: pack.to_string(),
            row: row(term, pack, &defaults, diagnostics),
        })
        .collect();
    let by_uuid = entries
        .iter()
        .enumerate()
        .map(|(i, e)| (e.uuid, TermId(i as u32)))
        .collect();
    Ok(TermTable {
        entries,
        by_iri,
        by_uuid,
        defaults,
        label_defaults,
    })
}

fn labels_or_default(
    term: &Term,
    field: fn(&Term) -> Option<&BTreeMap<String, String>>,
    default: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    let bare =
        term.labels.is_empty() && term.inverse_labels.is_none() && term.short_labels.is_none();
    if bare && term.kind == TermKind::Predicate {
        default.clone()
    } else {
        field(term).cloned().unwrap_or_default()
    }
}

fn default_row(
    defaults: Option<&BTreeMap<String, String>>,
    core: &str,
) -> Result<AxisRow, LoadRefusal> {
    fn one<T: Observed>(
        d: Option<&BTreeMap<String, String>>,
        core: &str,
    ) -> Result<T, LoadRefusal> {
        d.and_then(|d| d.get(T::AXIS))
            .and_then(|v| T::from_iri(v))
            .ok_or_else(|| LoadRefusal::MissingDefault {
                pack: core.to_string(),
                axis: T::AXIS,
            })
    }
    Ok(AxisRow {
        stratum: one(defaults, core)?,
        durability: one(defaults, core)?,
        retractability: one(defaults, core)?,
        projectability: one(defaults, core)?,
        force: one(defaults, core)?,
        symmetry: one(defaults, core)?,
        presentation: one(defaults, core)?,
        derivation: one(defaults, core)?,
        declared: BTreeMap::new(),
    })
}

fn row(term: &Term, pack: &str, d: &AxisRow, diagnostics: &mut Vec<Diagnostic>) -> AxisRow {
    let mut walk = Walk {
        term,
        pack,
        diagnostics,
    };
    let row = AxisRow {
        stratum: walk.axis(d.stratum),
        durability: walk.axis(d.durability),
        retractability: walk.axis(d.retractability),
        projectability: walk.axis(d.projectability),
        force: walk.axis(d.force),
        symmetry: walk.axis(d.symmetry),
        presentation: walk.axis(d.presentation),
        derivation: walk.axis(d.derivation),
        declared: term.axes.clone(),
    };
    for axis in term.axes.keys() {
        if !OBSERVED_AXES.contains(&axis.as_str()) {
            walk.note(axis, None);
        }
    }
    row
}

struct Walk<'a> {
    term: &'a Term,
    pack: &'a str,
    diagnostics: &'a mut Vec<Diagnostic>,
}

impl Walk<'_> {
    fn axis<T: Observed>(&mut self, default: T) -> T {
        let Some(chain) = self.term.axes.get(T::AXIS) else {
            return default;
        };
        if let Some(v) = chain.iter().find_map(|v| T::from_iri(v)) {
            return v;
        }
        self.note(T::AXIS, chain.first().cloned());
        default
    }

    fn note(&mut self, axis: &str, value: Option<String>) {
        let (pack, term) = (self.pack.to_string(), self.term.iri.clone());
        self.diagnostics.push(match value {
            Some(value) => Diagnostic::UnobservedValue {
                pack,
                term,
                axis: axis.to_string(),
                value,
            },
            None => Diagnostic::UnobservedAxis {
                pack,
                term,
                axis: axis.to_string(),
            },
        });
    }
}
