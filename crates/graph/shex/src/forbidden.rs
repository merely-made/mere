//! What the specification forbids to shapes that lead back to themselves (5.7.2 and 5.7.4).

use std::collections::BTreeSet;

use mere_shapes::links;
use rbe::MatchCond;
use shex_ast::ir::schema_ir::SchemaIR;
use shex_ast::ir::shape_expr::ShapeExpr;
use shex_ast::{Cond, Pred, ShapeLabelIdx};

use crate::schema::{SchemaError, expression, invalid};

/// How a shape leads to another one.
struct Link {
    to: usize,
    /// Whether both are about the same node.
    direct: bool,
    kind: Kind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Usual,
    Not,
    /// The values of an `EXTRA` predicate can fail to conform.
    Extra,
}

/// Says for each shape whether it is below an odd number of `NOT`s where shapes lead back to themselves. There, a node
/// that is not known yet has to be taken for one that does not conform.
pub(crate) fn odd(ir: &SchemaIR) -> Result<Vec<bool>, SchemaError> {
    let links: Vec<_> = (0..ir.shapes_counter())
        .map(|at| links_of(ir, at))
        .collect();
    let targets = |links: &Vec<Link>| links.iter().map(|it| it.to).collect();
    let direct = |links: &Vec<Link>| -> Vec<_> {
        let direct = links.iter().filter(|it| it.direct);
        direct.map(|it| it.to).collect()
    };
    let names = |groups: &[usize], group: usize| {
        let members = (0..groups.len()).filter(|&at| groups[at] == group);
        let mut names: Vec<_> = members.map(|at| name(ir, at)).collect();
        names.sort();
        names.join(", ")
    };

    let same_node: Vec<Vec<usize>> = links.iter().map(direct).collect();
    let groups = links::groups(&same_node);
    for (at, links) in same_node.iter().enumerate() {
        if links.iter().any(|&to| groups[to] == groups[at]) {
            let names = names(&groups, groups[at]);
            return Err(invalid(format!(
                "the definition of a shape refers to itself: {names}"
            )));
        }
    }

    let groups = links::groups(&links.iter().map(targets).collect::<Vec<_>>());
    let has_triples = |&at: &usize| matches!(expression(ir, at), ShapeExpr::Shape(_));
    let mut next: Vec<_> = (0..links.len()).filter(has_triples).collect();
    let mut odd = vec![None; links.len()];
    next.iter().for_each(|&at| odd[at] = Some(false));
    while let Some(at) = next.pop() {
        for link in links[at].iter().filter(|it| groups[it.to] == groups[at]) {
            let below = odd[at].map(|odd| odd != (link.kind == Kind::Not));
            let before = odd[link.to];
            if link.kind == Kind::Extra || (before.is_some() && before != below) {
                let names = names(&groups, groups[at]);
                return Err(invalid(format!(
                    "whether a node conforms would depend on that it does not, by NOT or EXTRA: {names}"
                )));
            }
            if before.is_none() {
                odd[link.to] = below;
                next.push(link.to);
            }
        }
    }
    Ok(odd.into_iter().map(|it| it == Some(true)).collect())
}

/// A shape for a person who reads the schema.
pub(crate) fn name(ir: &SchemaIR, at: usize) -> String {
    let index = ShapeLabelIdx::from(at);
    let path = ir.path_of(&index).map(|path| path.to_string());
    path.unwrap_or_else(|| ir.show_idx(&index))
}

fn links_of(ir: &SchemaIR, at: usize) -> Vec<Link> {
    let mut links = Vec::new();
    let mut add = |to: &ShapeLabelIdx, direct, kind| {
        let to = usize::from(*to);
        links.push(Link { to, direct, kind });
    };
    match expression(ir, at) {
        ShapeExpr::ShapeAnd { exprs } | ShapeExpr::ShapeOr { exprs } => {
            exprs.iter().for_each(|it| add(it, true, Kind::Usual));
        },
        ShapeExpr::ShapeNot { expr } => add(expr, true, Kind::Not),
        ShapeExpr::Ref { idx } => add(idx, true, Kind::Usual),
        ShapeExpr::TripleTerm(triple) => {
            for part in triple.references() {
                add(&part, false, Kind::Usual);
            }
        },
        ShapeExpr::Shape(shape) => {
            shape
                .extends()
                .iter()
                .for_each(|it| add(it, false, Kind::Usual));
            // The recursion check considers both directions of the named predicate.
            let is_extra = |of: &Pred| shape.extra().iter().any(|it| it.iri() == of.iri());
            for (_, predicate, cond) in shape.triple_expr().components() {
                let kind = match is_extra(predicate) {
                    true => Kind::Extra,
                    false => Kind::Usual,
                };
                references(cond, &mut |it| add(it, false, kind));
            }
            // `EXTRA` is also about the constraints of the shapes that this one extends.
            let extended = shape.extends().iter().filter(|_| !shape.extra().is_empty());
            let extended = extended.flat_map(|it| ir.extend_alternatives(it));
            let extended: BTreeSet<_> = extended
                .flat_map(|it| it.bucket_shapes().to_vec())
                .collect();
            for at in extended {
                let ShapeExpr::Shape(shape) = expression(ir, usize::from(at)) else {
                    continue;
                };
                for (_, predicate, cond) in shape.triple_expr().components() {
                    if is_extra(predicate) {
                        references(cond, &mut |it| add(it, false, Kind::Extra));
                    }
                }
            }
        },
        ShapeExpr::NodeConstraint(_) | ShapeExpr::External {} | ShapeExpr::Empty => {},
    }
    // A node also conforms to a shape if it conforms to one that extends it.
    let index = ShapeLabelIdx::from(at);
    for child in ir.children(&index) {
        add(&child, false, Kind::Usual);
        ir.besides(&child)
            .iter()
            .for_each(|it| add(it, false, Kind::Usual));
    }
    links
}

pub(crate) fn references(cond: &Cond, give: &mut impl FnMut(&ShapeLabelIdx)) {
    match cond {
        MatchCond::Single(one) => {
            if let Some(shex_ast::cond_kind::CondKind::Reifiers(blocks)) = one.kind() {
                for shape in blocks.iter().filter_map(|block| block.shape()) {
                    give(&shape);
                }
            }
        },
        MatchCond::Ref(to) => give(to),
        MatchCond::And(conds) => conds.iter().for_each(|it| references(it, give)),
    }
}
