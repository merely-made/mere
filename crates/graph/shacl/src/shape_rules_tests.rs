//! For each syntax rule of SHACL 1.2 Core, a shape that breaks it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use oxrdf::Term;

use super::*;

const SUITE: &str = "shacl12-test-suite/tests";
const PIN: &str = "e79670afeeff120e9b3671f3be0913f2055f1f74";

/// The rule, its findings (each a constraint component with a path, or `-` for none and `*` for one of several
/// steps), and a graph. The names of the rules are those of the specification.
const BROKEN: &str = r#"
in-node | Node in | <urn:S> sh:in "a" .
SHACL-list | Node in | <urn:S> sh:in [ rdf:first 1 ] .
SHACL-list | Node in | <urn:S> sh:in [ rdf:rest () ] .
SHACL-list | Node in | <urn:S> sh:in [ rdf:first 1, 2 ; rdf:rest () ] .
SHACL-list | Node in | <urn:S> sh:in [ rdf:first 1 ; rdf:rest (), (2) ] .
SHACL-list | Node in | <urn:S> sh:in _:list . _:list rdf:first 1 ; rdf:rest _:list .
SHACL-list | Node in | <urn:S> sh:in () . rdf:nil rdf:first 1 .
SHACL-list | Node in | <urn:S> sh:in () . rdf:nil rdf:rest () .
SHACL-list | Node in | <urn:S> sh:in () . rdf:nil rdf:first 1 ; rdf:rest () .
in-maxCount | MaxCount in | <urn:S> sh:in (1), (2) .
entailment-nodeKind | NodeKind - | <urn:g> sh:entailment "a" .
targetClass-nodeKind | NodeKind targetClass | <urn:S> sh:targetClass "a" .
implicit-targetClass-nodeKind | Or - | [] a sh:NodeShape, rdfs:Class .
targetSubjectsOf-nodeKind | NodeKind targetSubjectsOf | <urn:S> sh:targetSubjectsOf "a" .
targetObjectsOf-nodeKind | NodeKind targetObjectsOf | <urn:S> sh:targetObjectsOf "a" .
targetWhere-node | NodeKind severity | <urn:S> sh:targetWhere [ sh:severity "a" ] .
shape-nodeKind | NodeKind - | <urn:x> sh:shape "a" .
severity-maxCount | MaxCount severity | <urn:S> a sh:NodeShape ; sh:severity sh:Info, sh:Warning .
severity-nodeKind | NodeKind severity | <urn:S> a sh:NodeShape ; sh:severity "a" .
message-datatype | Datatype message | <urn:S> a sh:NodeShape ; sh:message 1 .
deactivated-maxCount | MaxCount deactivated | <urn:S> a sh:NodeShape ; sh:deactivated true, false .
deactivated-datatype | Or deactivated | <urn:S> a sh:NodeShape ; sh:deactivated <urn:x> .
condition-node | NodeKind severity | <urn:S> a sh:NodeShape ; sh:condition [ sh:severity "a" ] .
NodeShape-path-maxCount | MaxCount path | <urn:S> a sh:NodeShape ; sh:path <urn:p> .
path-maxCount | Xone - | <urn:S> sh:path <urn:p>, <urn:q> ; sh:minCount 1 .
path-node | Xone - | <urn:S> sh:path "a" ; sh:minCount 1 .
PropertyShape-path-minCount | MinCount path | <urn:S> a sh:PropertyShape .
path-values | MaxCount values, Xone - | <urn:S> a sh:PropertyShape ; sh:path <urn:p> ; sh:values 1, 2 .
path-defaultValue | MaxCount defaultValue, Xone - | <urn:S> a sh:PropertyShape ; sh:path <urn:p> ; sh:defaultValue 1, 2 .
path-values-iri | Or -, Xone - | <urn:S> a sh:PropertyShape ; sh:path [ sh:inversePath <urn:p> ] ; sh:values 1 .
path-values-iri | Or -, Xone - | <urn:S> a sh:PropertyShape ; sh:path [ sh:inversePath <urn:p> ] ; sh:defaultValue 1 .
path-sequence | Xone - | <urn:S> sh:path ( <urn:p> ) ; sh:minCount 1 .
path-sequence | Xone - | <urn:S> sh:path ( <urn:p> "a" ) ; sh:minCount 1 .
path-sequence | Xone - | <urn:S> sh:path [ rdf:first <urn:p> ] ; sh:minCount 1 .
path-alternative | Xone - | <urn:S> sh:path [ sh:alternativePath ( <urn:p> ) ] ; sh:minCount 1 .
path-alternative | Xone - | <urn:S> sh:path [ sh:alternativePath ( <urn:p> <urn:q> ) ; <urn:x> 1 ] ; sh:minCount 1 .
path-alternative | Xone - | <urn:S> sh:path [ sh:alternativePath ( <urn:p> <urn:q> ), ( <urn:q> <urn:r> ) ] ; sh:minCount 1 .
path-alternative | Xone - | <urn:S> sh:path ( <urn:p> [ sh:alternativePath ( <urn:q> "a" ) ] ) ; sh:minCount 1 .
path-inverse | Xone - | <urn:S> sh:path [ sh:inversePath <urn:p>, <urn:q> ] ; sh:minCount 1 .
path-inverse | Xone - | <urn:S> sh:path [ sh:inversePath [ sh:inversePath "a" ] ] ; sh:minCount 1 .
path-zero-or-more | Xone - | <urn:S> sh:path [ sh:zeroOrMorePath <urn:p>, <urn:q> ] ; sh:minCount 1 .
path-one-or-more | Xone - | <urn:S> sh:path [ sh:oneOrMorePath <urn:p>, <urn:q> ] ; sh:minCount 1 .
path-zero-or-one | Xone - | <urn:S> sh:path [ sh:zeroOrOnePath <urn:p>, <urn:q> ] ; sh:minCount 1 .
path-zero-or-more | Xone - | <urn:S> sh:path [ sh:zeroOrMorePath "a" ] ; sh:minCount 1 .
path-zero-or-more | Xone - | <urn:S> sh:path [ sh:zeroOrMorePath <urn:p> ; <urn:x> 1 ] ; sh:minCount 1 .
path-one-or-more | Xone - | <urn:S> sh:path [ sh:oneOrMorePath "a" ] ; sh:minCount 1 .
path-one-or-more | Xone - | <urn:S> sh:path [ sh:oneOrMorePath <urn:p> ; <urn:x> 1 ] ; sh:minCount 1 .
path-zero-or-one | Xone - | <urn:S> sh:path [ sh:zeroOrOnePath "a" ] ; sh:minCount 1 .
path-zero-or-one | Xone - | <urn:S> sh:path [ sh:zeroOrOnePath <urn:p> ; <urn:x> 1 ] ; sh:minCount 1 .
path-metarule | Xone - | <urn:S> sh:path [] ; sh:minCount 1 .
path-metarule | Xone - | <urn:S> sh:path [ sh:inversePath <urn:p> ; sh:zeroOrMorePath <urn:p> ] ; sh:minCount 1 .
shapesGraph-nodeKind | NodeKind - | <urn:x> sh:shapesGraph "a" .
dataGraph-nodeKind | NodeKind - | <urn:x> sh:dataGraph "a" .
incomplete-datatype | Datatype incomplete | <urn:x> sh:incomplete "a" .
incompleteURIStart-datatype | Datatype incompleteURIStart | <urn:x> sh:incompleteURIStart "a" .
incompleteURIStart-subject | NodeKind - | [] sh:incompleteURIStart true .
class-nodeKind | Or class | <urn:S> sh:class "a" .
class-nodeKind | Or class | <urn:S> sh:class ( <urn:C> "a" ) .
datatype-maxCount | MaxCount datatype | <urn:S> sh:datatype <urn:a>, <urn:b> .
datatype-nodeKind | Or datatype | <urn:S> sh:datatype ( <urn:a> "a" ) .
nodeKind-maxCount | MaxCount nodeKind | <urn:S> sh:nodeKind sh:IRI, sh:Literal .
nodeKind-nodeKind | Or nodeKind | <urn:S> sh:nodeKind "a" .
nodeKind-in | Or nodeKind | <urn:S> sh:nodeKind <urn:x> .
nodeKind-in | Or nodeKind | <urn:S> sh:nodeKind ( sh:IRI sh:BlankNodeOrIRI ) .
minCount-scope | Xone - | <urn:S> sh:minCount 1 .
minCount-maxCount | MaxCount minCount | <urn:S> sh:path <urn:p> ; sh:minCount 1, 2 .
minCount-datatype | Datatype minCount | <urn:S> sh:path <urn:p> ; sh:minCount "a" .
maxCount-scope | Xone - | <urn:S> sh:maxCount 1 .
maxCount-maxCount | MaxCount maxCount | <urn:S> sh:path <urn:p> ; sh:maxCount 1, 2 .
maxCount-datatype | Datatype maxCount | <urn:S> sh:path <urn:p> ; sh:maxCount 1.5 .
minExclusive-nodeKind | NodeKind minExclusive | <urn:S> sh:minExclusive <urn:x> .
minExclusive-maxCount | MaxCount minExclusive | <urn:S> sh:minExclusive 1, 2 .
minInclusive-nodeKind | NodeKind minInclusive | <urn:S> sh:minInclusive <urn:x> .
minInclusive-maxCount | MaxCount minInclusive | <urn:S> sh:minInclusive 1, 2 .
maxExclusive-nodeKind | NodeKind maxExclusive | <urn:S> sh:maxExclusive <urn:x> .
maxExclusive-maxCount | MaxCount maxExclusive | <urn:S> sh:maxExclusive 1, 2 .
maxInclusive-nodeKind | NodeKind maxInclusive | <urn:S> sh:maxInclusive <urn:x> .
maxInclusive-maxCount | MaxCount maxInclusive | <urn:S> sh:maxInclusive 1, 2 .
minLength-datatype | Datatype minLength | <urn:S> sh:minLength "a" .
minLength-maxCount | MaxCount minLength | <urn:S> sh:minLength 1, 2 .
maxLength-datatype | Datatype maxLength | <urn:S> sh:maxLength "a" .
maxLength-maxCount | MaxCount maxLength | <urn:S> sh:maxLength 1, 2 .
pattern-datatype | Datatype pattern | <urn:S> sh:pattern 1 .
multiple-parameters | MaxCount pattern | <urn:S> sh:pattern "a", "b" .
flags-datatype | Datatype flags | <urn:S> sh:pattern "a" ; sh:flags 1 .
multiple-parameters | MaxCount flags | <urn:S> sh:pattern "a" ; sh:flags "i", "s" .
singleLine-datatype | Datatype singleLine | <urn:S> sh:singleLine "a" .
singleLine-maxCount | MaxCount singleLine | <urn:S> sh:singleLine true, false .
languageIn-node | MemberShape languageIn | <urn:S> sh:languageIn "en" .
languageIn-members-datatype | MemberShape languageIn | <urn:S> sh:languageIn ( "en" 1 ) .
languageIn-maxCount | MaxCount languageIn | <urn:S> sh:languageIn ( "en" ), ( "de" ) .
uniqueLang-datatype | Datatype uniqueLang | <urn:S> sh:path <urn:p> ; sh:uniqueLang "a" .
uniqueLang-maxCount | MaxCount uniqueLang | <urn:S> sh:path <urn:p> ; sh:uniqueLang true, false .
uniqueLang-scope | Xone - | <urn:S> sh:uniqueLang true .
memberShape-node | Node memberShape | <urn:S> sh:memberShape [ sh:path <urn:p> ] .
memberShape-node | NodeKind severity | <urn:S> sh:memberShape [ sh:severity "a" ] .
minListLength-datatype | Datatype minListLength | <urn:S> sh:minListLength 1.5 .
minListLength-minInclusive | MinInclusive minListLength | <urn:S> sh:minListLength -1 .
minListLength-maxCount | MaxCount minListLength | <urn:S> sh:minListLength 1, 2 .
maxListLength-datatype | Datatype maxListLength | <urn:S> sh:maxListLength 1.5 .
maxListLength-minInclusive | MinInclusive maxListLength | <urn:S> sh:maxListLength -1 .
maxListLength-maxCount | MaxCount maxListLength | <urn:S> sh:maxListLength 1, 2 .
uniqueMembers-datatype | Datatype uniqueMembers | <urn:S> sh:uniqueMembers "a" .
uniqueMembers-maxCount | MaxCount uniqueMembers | <urn:S> sh:uniqueMembers true, false .
equals-nodeKind | Node * | <urn:S> sh:equals "a" .
disjoint-nodeKind | Node * | <urn:S> sh:disjoint ( <urn:p> ) .
subsetOf-nodeKind | Node * | <urn:S> sh:subsetOf "a" .
lessThan-nodeKind | Node * | <urn:S> sh:path <urn:p> ; sh:lessThan "a" .
lessThan-scope | Xone - | <urn:S> sh:lessThan <urn:p> .
lessThanOrEquals-nodeKind | Node * | <urn:S> sh:path <urn:p> ; sh:lessThanOrEquals "a" .
lessThanOrEquals-scope | Xone - | <urn:S> sh:lessThanOrEquals <urn:p> .
not-node | NodeKind severity | <urn:S> sh:not [ sh:severity "a" ] .
and-node | MemberShape -, Node and | <urn:S> sh:and "a" .
and-members-node | MemberShape - | <urn:S> sh:and ( <urn:T> [ sh:severity "a" ] ) .
or-node | MemberShape -, Node or | <urn:S> sh:or "a" .
or-members-node | MemberShape - | <urn:S> sh:or ( <urn:T> [ sh:severity "a" ] ) .
xone-node | MemberShape -, Node xone | <urn:S> sh:xone "a" .
xone-members-node | MemberShape - | <urn:S> sh:xone ( <urn:T> [ sh:severity "a" ] ) .
node-node | MaxCount path | <urn:S> sh:node [ sh:path <urn:p> ] .
node-node | NodeKind severity | <urn:S> sh:node [ sh:severity "a" ] .
property-node | MinCount path | <urn:S> sh:property [ sh:minLength 1 ] .
property-node | NodeKind severity | <urn:S> sh:property [ sh:path <urn:p> ; sh:severity "a" ] .
someValue-shape | NodeKind severity | <urn:S> sh:path <urn:p> ; sh:someValue [ sh:severity "a" ] .
qualifiedValueShape-node | NodeKind severity | <urn:S> sh:path <urn:p> ; sh:qualifiedValueShape [ sh:severity "a" ] .
multiple-parameters | MaxCount qualifiedValueShape | <urn:S> sh:path <urn:p> ; sh:qualifiedValueShape <urn:T>, <urn:U> .
multiple-parameters | MaxCount qualifiedValueShapesDisjoint | <urn:S> sh:path <urn:p> ; sh:qualifiedValueShapesDisjoint true, false .
multiple-parameters | MaxCount qualifiedMinCount | <urn:S> sh:path <urn:p> ; sh:qualifiedMinCount 1, 2 .
multiple-parameters | MaxCount qualifiedMaxCount | <urn:S> sh:path <urn:p> ; sh:qualifiedMaxCount 1, 2 .
qualifiedValueShape-scope | Xone - | <urn:S> sh:qualifiedValueShape <urn:T> .
qualifiedValueShapesDisjoint-datatype | Datatype qualifiedValueShapesDisjoint | <urn:S> sh:path <urn:p> ; sh:qualifiedValueShapesDisjoint "a" .
qualifiedMinCount-datatype | Datatype qualifiedMinCount | <urn:S> sh:path <urn:p> ; sh:qualifiedMinCount "a" .
qualifiedMaxCount-datatype | Datatype qualifiedMaxCount | <urn:S> sh:path <urn:p> ; sh:qualifiedMaxCount "a" .
reifierShape-node | Node reifierShape | <urn:S> sh:path <urn:p> ; sh:reifierShape [ sh:path <urn:q> ] .
reifierShape-node | NodeKind severity | <urn:S> sh:path <urn:p> ; sh:reifierShape [ sh:severity "a" ] .
reifierShape-node | Xone - | <urn:S> sh:path [ sh:inversePath <urn:p> ] ; sh:reifierShape <urn:T> .
reificationRequired-datatype | Datatype reificationRequired | <urn:S> sh:path <urn:p> ; sh:reificationRequired "a" .
multiple-parameters | MaxCount reificationRequired | <urn:S> sh:path <urn:p> ; sh:reificationRequired true, false .
closed-datatype | Or closed | <urn:S> sh:closed <urn:x> .
multiple-parameters | MaxCount closed | <urn:S> sh:closed true, false .
multiple-parameters | MaxCount ignoredProperties | <urn:S> sh:closed true ; sh:ignoredProperties ( <urn:p> ), ( <urn:q> ) .
ignoredProperties-node | MemberShape ignoredProperties | <urn:S> sh:closed true ; sh:ignoredProperties "a" .
ignoredProperties-members-nodeKind | MemberShape ignoredProperties | <urn:S> sh:closed true ; sh:ignoredProperties ( <urn:p> "a" ) .
rootClass-nodeKind | Or rootClass | <urn:S> sh:rootClass "a" .
uniqueValuesFor-node | Or uniqueValuesFor | <urn:S> sh:uniqueValuesFor ( <urn:p> "a" ) .
"#;

/// What makes a node a shape, each with a value that breaks no rule.
const PARAMETERS: &str = "targetClass <urn:C>, targetNode 1, targetObjectsOf <urn:p>, targetSubjectsOf <urn:p>,
    targetWhere <urn:T>, and (), class <urn:C>, closed true, datatype <urn:D>, disjoint <urn:p>, equals <urn:p>,
    expression 1, flags 'i', hasValue 1, ignoredProperties (), in (1), languageIn (), lessThan <urn:p>,
    lessThanOrEquals <urn:p>, maxCount 1, maxExclusive 1, maxInclusive 1, maxLength 1, maxListLength 1,
    memberShape <urn:T>, minCount 1, minExclusive 1, minInclusive 1, minLength 1, minListLength 1, node <urn:T>,
    nodeByExpression 1, nodeKind sh:IRI, not <urn:T>, or (), pattern 'a', property <urn:P>, qualifiedMaxCount 1,
    qualifiedMinCount 1, qualifiedValueShape <urn:T>, qualifiedValueShapesDisjoint true, reificationRequired true,
    reifierShape <urn:T>, rootClass <urn:C>, singleLine true, someValue <urn:T>, sparql <urn:Q>, subsetOf <urn:p>,
    uniqueLang true, uniqueMembers true, uniqueValuesFor <urn:p>, xone ()";

fn report(turtle: &str) -> ValidationReport {
    let prefixes = "@prefix sh: <http://www.w3.org/ns/shacl#> .
        @prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .";
    let data = mere::parse_turtle(&format!("{prefixes}\n{turtle}"), None).unwrap();
    check_syntax(data, &meta_shapes().unwrap()).unwrap()
}

#[test]
fn a_shape_that_breaks_a_rule_is_refused() {
    let sh = |name: &str| {
        name.strip_prefix("http://www.w3.org/ns/shacl#")
            .unwrap_or("*")
            .to_owned()
    };
    let mut wrong = String::new();
    for line in BROKEN.lines().filter(|line| !line.is_empty()) {
        let [rule, expected, turtle] = *line.splitn(3, " | ").collect::<Vec<_>>() else {
            panic!("{line}");
        };
        let report = report(turtle);
        let findings = report
            .findings
            .iter()
            .filter(|finding| finding.severity.ends_with("#Violation"));
        let found: BTreeSet<String> = findings
            .map(|finding| {
                let Term::NamedNode(component) = &finding.constraint_component else {
                    panic!()
                };
                let component = sh(component.as_str()).replace("ConstraintComponent", "");
                let path = finding
                    .path
                    .as_ref()
                    .map_or("-".to_owned(), |path| sh(&path.to_string()));
                format!("{component} {path}")
            })
            .collect();
        let expected: BTreeSet<String> = expected.split(", ").map(str::to_owned).collect();
        if found != expected || report.conforms {
            wrong += &format!("{rule} | {expected:?} | {turtle}\n    {found:?}\n");
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}

#[test]
fn each_parameter_makes_a_shape() {
    for parameter in PARAMETERS.split(',') {
        let shape = |severity: &str| {
            let path = "<urn:P> sh:path <urn:p>";
            let turtle = format!(
                "<urn:S> sh:path <urn:p> ; sh:{} ; sh:severity {severity} . {path} .",
                parameter.trim()
            );
            report(&turtle)
        };
        assert!(
            shape("sh:Info").conforms,
            "{parameter}: {:#?}",
            shape("sh:Info").findings
        );
        assert!(!shape("'a'").conforms, "{parameter}");
    }
}

#[test]
fn an_empty_list_is_only_a_warning() {
    let report = report("<urn:S> sh:in () ; sh:xone () .");
    assert!(report.conforms);
    let findings: Vec<_> = report
        .findings
        .iter()
        .map(|finding| {
            (
                finding.severity.as_str(),
                finding.path.as_ref().unwrap().to_string(),
            )
        })
        .collect();
    let warning = |name: &str| {
        (
            "http://www.w3.org/ns/shacl#Warning",
            format!("http://www.w3.org/ns/shacl#{name}"),
        )
    };
    assert_eq!(findings, [warning("in"), warning("xone")]);
}

fn files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, found);
        } else if path.extension().is_some_and(|kind| kind == "ttl")
            && !path.ends_with("manifest.ttl")
        {
            found.push(path);
        }
    }
}

#[test]
#[ignore = "needs the W3C suites in paredros"]
fn no_shape_of_the_w3c_suite_is_refused() {
    let checkout = mere_test_suites::suite("data-shapes");
    mere_test_suites::assert_pinned(&checkout, SUITE, PIN);
    let mut all = Vec::new();
    files(&checkout.join(SUITE), &mut all);
    let workers = std::thread::available_parallelism().map_or(1, usize::from);
    let noted: BTreeSet<String> = std::thread::scope(|scope| {
        let threads: Vec<_> = all
            .chunks(all.len().div_ceil(workers))
            .map(|files| {
                scope.spawn(move || {
                    let meta = meta_shapes().unwrap();
                    let noted = files.iter().filter(|file| {
                        let text = std::fs::read_to_string(file).unwrap();
                        let shapes = mere::parse_turtle(&text, Some("urn:suite")).unwrap();
                        let report = check_syntax(shapes, &meta).unwrap();
                        assert!(
                            report.conforms,
                            "{}: {:#?}",
                            file.display(),
                            report.findings
                        );
                        !report.findings.is_empty()
                    });
                    let name =
                        |file: &PathBuf| file.file_stem().unwrap().to_string_lossy().into_owned();
                    noted.map(name).collect::<Vec<_>>()
                })
            })
            .collect();
        threads
            .into_iter()
            .flat_map(|thread| thread.join().unwrap())
            .collect()
    });
    println!(
        "SHACL12-SYNTAX pass {} with warnings {}",
        all.len(),
        noted.len()
    );
    let empty_lists = ["in-002", "in-003", "xone-002", "xone-003"];
    assert_eq!(noted, empty_lists.map(str::to_owned).into());
}

#[test]
fn these_shapes_follow_their_own_rules() {
    let shapes = mere::parse_turtle(META_SHAPES, None).unwrap();
    let report = check_syntax(shapes, &meta_shapes().unwrap()).unwrap();
    assert!(report.findings.is_empty(), "{:#?}", report.findings);
}
