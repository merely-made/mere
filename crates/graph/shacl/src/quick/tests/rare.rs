//! What the random cases meet too seldom.

use super::*;

fn over(data: impl Into<String>, shapes: &str, selector: GraphSelector) -> Case {
    Case {
        data: data.into(),
        shapes: shapes.into(),
        selector,
        edition: Edition::V1_2,
        disallows: None,
        as_rdf: true,
    }
}

/// The nodes that the report is about, if the quick check leaves only those.
fn reported(case: &Case) -> Vec<String> {
    let report = compare(case).unwrap();
    settled(case).unwrap();
    let nodes = report.findings.iter().map(|it| it.focus_node.to_string());
    nodes.collect()
}

#[test]
fn a_condition_is_for_the_property_shapes_too() {
    let case = over(
        ":a :p 1 . :b :p 1 ; :q 1 .",
        ":S sh:targetSubjectsOf :p ; sh:condition [ sh:path :q ; sh:minCount 1 ] ;
            sh:property [ sh:path :p ; sh:maxCount 0 ] .",
        GraphSelector::Default,
    );
    assert_eq!(reported(&case), ["<https://e.example/b>"]);
}

/// The values of several properties are read at once, and those of each graph come by themselves.
#[test]
fn a_node_has_the_values_of_all_graphs() {
    let data = ":n :a 1 ; :c 1 . :g { :n :b 1 ; :d 1 } :h { :n :a 2 ; :c 2 }";
    let shapes = |rule: &str| {
        let property = |name| format!("sh:property [ sh:path :{name} ; {rule} ]");
        let properties = ["a", "b", "c", "d"].map(property).join(" ; ");
        format!(":S sh:targetNode :n ; {properties} .")
    };
    let least = over(data, &shapes("sh:minCount 1"), GraphSelector::Union);
    assert!(reported(&least).is_empty());
    let most = over(data, &shapes("sh:maxCount 1"), GraphSelector::Union);
    assert_eq!(reported(&most).len(), 2);
}

/// What a node is a value of is not among the rows that are read at once.
#[test]
fn a_way_back_from_a_node_with_several_properties() {
    let case = over(
        ":a :p :b ; :q 1 . :b :p 1 ; :q 1 .",
        ":S sh:targetSubjectsOf :p ; sh:property [ sh:path :p ; sh:maxCount 1 ],
            [ sh:path :q ; sh:minCount 1 ], [ sh:path [ sh:inversePath :p ] ; sh:minCount 1 ] .",
        GraphSelector::Default,
    );
    assert_eq!(reported(&case), ["<https://e.example/a>"]);
}

/// With so many instances, the quick check asks for the types of the first few nodes.
#[test]
fn one_of_several_types_is_enough() {
    let instances = (0..500).map(|at| format!(":n{at} a :B, :C, :D .\n"));
    let data: String = instances.chain([":m a :B, :D .".to_owned()]).collect();
    let shapes = ":S sh:targetNode :n1 ; sh:class :C . :T sh:targetNode :m ; sh:class :C .";
    let case = over(data, shapes, GraphSelector::Default);
    assert_eq!(reported(&case), ["<https://e.example/m>"]);
}

#[test]
fn some_targets_are_for_rudof() {
    let data = ":a a :C ; :p 1 . :b :p 1 .";
    let shapes = ":S sh:targetWhere [ sh:class :C ] ; sh:property [ sh:path :p ; sh:maxCount 0 ] .";
    let case = over(data, shapes, GraphSelector::Default);
    assert_eq!(reported(&case), ["<https://e.example/a>"]);

    // One without a target, and one with a malformed target
    let targets = [("_:b", true), ("[ :unknown 1 ]", false)];
    for (target, is_right) in targets {
        let shapes = format!(":S sh:targetNode {target} ; sh:class :D .");
        assert!(CompiledShapes::new(&graph(&shapes)).is_ok());
        let report = compare(&over(data, &shapes, GraphSelector::Default));
        assert_eq!(report.map(|it| it.conforms), is_right.then_some(true));
    }
}
