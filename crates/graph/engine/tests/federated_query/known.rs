//! Which values are worth sending: at least one query for each rule of it.

use spargebra::SparqlParser;

use super::sending::values;
use super::{DOWN, ONE, PREFIXES, TWO, ask, at_once, granted, sent, world};

const HERE: &str = r#":a :name "A" ; :age 3 . :b :name "B" ; :age 5 . :c :name "C" ; :age 7 .
    :g { :a :name "A" ; :old 3 . :b :name "B" . :d :name "D" ; :old 3 . }
    :h { :c :name "C" . :d :name "D" . }"#;
const THERE: &str = r#":x :called "A" ; :born 3 . :y :called "B" ; :born 5 . :z :called "C" ; :born 9 .
    :u :called "D" ; :born 9 ."#;
const SECOND: &str = r#"[] :called "A" . :q :called "B" . :r :called "C" ."#;

/// Each case has the names that go to the first server, how many rows the answer has, and a pattern, which can go on
/// in the next line. `*` is a request without values, and `-` is none at all.
fn check(cases: &str) {
    let mut all: Vec<String> = Vec::new();
    for line in cases.lines().map(str::trim) {
        if line.contains(" | ") {
            all.push(line.to_owned());
        } else if !line.is_empty() && !line.starts_with('#') {
            *all.last_mut().unwrap() += &format!(" {line}");
        }
    }
    let mut wrong = String::new();
    for case in all {
        let [expected, count, pattern] = *case.splitn(3, " | ").collect::<Vec<_>>() else {
            panic!("{case}");
        };
        let world = world(THERE, SECOND);
        let called = "SERVICE one:sparql { ?x :called ?name }";
        let query = format!("SELECT * {{ {} }}", pattern.replace("CALLED", called));
        let grants = granted(&[(ONE, &["name"]), (TWO, &["name"]), (DOWN, &["name"])]);
        let (rows, calls) = ask(&world, HERE, &query, grants).unwrap();

        let mut names = Vec::new();
        for (server, text) in sent(&world) {
            let values = values(&text);
            if server != "two.example" {
                names.extend(if values.is_empty() {
                    vec!["*".to_owned()]
                } else {
                    values
                });
            }
        }
        let shown = if names.is_empty() {
            "-".to_owned()
        } else {
            names.join(" ")
        };
        let calls = calls.iter().filter(|call| call.endpoint.as_str() != TWO);
        let counted: usize = calls.map(|call| call.sent).sum();
        let whole = SparqlParser::new().parse_query(&format!("{PREFIXES} {query}"));
        let whole = at_once(&world, HERE, &whole.unwrap()).unwrap();
        // Blank nodes have other names each time.
        let [mut rows, mut whole] = [rows, whole].map(|rows| {
            let rows = rows.iter().map(|row| {
                let cells = row.split(' ').map(|cell| cell.split("_:").next().unwrap());
                cells.collect::<Vec<_>>().join(" ")
            });
            rows.collect::<Vec<_>>()
        });
        rows.sort();
        whole.sort();
        if shown != expected
            || counted != names.iter().filter(|name| *name != "*").count()
            || rows.len().to_string() != count
            || rows != whole
        {
            let (rows, whole) = (rows.join("\n    "), whole.join("\n    "));
            wrong +=
                &format!("{case}\n  {shown}, {counted}\n    {rows}\n  all at once\n    {whole}\n");
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}

#[test]
fn the_rest_of_the_query_rules_values_out() {
    check(
        "
        A B C | 3 | ?s :name ?name CALLED
        A B C | 3 | CALLED ?s :name ?name
        * | 4 | CALLED
        - | 0 | ?s :foo ?name CALLED
        B C | 2 | ?s :name ?name ; :age ?age FILTER(?age > 4) CALLED
        B C | 2 | { ?s :name ?name CALLED } ?s :age ?age FILTER(?age > 4)
        A B | 1 | ?s :name ?name CALLED FILTER(?name < 'C' && ?x != :x)
        A | 1 | ?s :name ?name CALLED VALUES ?name { 'A' 'D' }
        3 5 7 A | 1 | { ?s :name ?name FILTER(?s = :a) } UNION { ?s :age ?name } CALLED
        B C | 2 | ?s :name ?name CALLED MINUS { ?s :age 3 }
        # A row without a name goes with each name.
        * | 12 | ?s :age ?n OPTIONAL { ?s :foo ?name } CALLED
        # A clause without a variable is a question, too.
        * | 3 | ?s :name ?name SERVICE one:sparql { :x :called 'A' }
        * | 0 | ?s :name ?name SERVICE one:sparql { :x :called 'B' }
        # A SELECT hides what a condition is about.
        B | 1 | { ?s :name ?name ; :age ?n { SELECT ?name ?x { CALLED } } } FILTER(?n = 5)
        # One that waits for its own answer rules nothing out,
        A B C | 3 | ?s :name ?name CALLED FILTER EXISTS { SERVICE two:sparql { ?y :called ?name } }
        A B C | 3 | ?s :name ?name FILTER EXISTS { CALLED } SERVICE two:sparql { ?y :called ?name }
        A B C | 1 | ?s :name ?name CALLED MINUS { SERVICE two:sparql { ?y :called ?name } FILTER(?name < 'C') }
        A B C | 3 | ?s :name ?name CALLED
            { ?q :name ?name FILTER EXISTS { SERVICE two:sparql { ?y :called ?name } } }
        A B C | 3 | ?s :name ?name CALLED
            { { SERVICE two:sparql { ?k :called ?name } } UNION { ?s :foo ?m } } FILTER(BOUND(?k))
        A B C | 3 | ?s :name ?name CALLED
            { { ?s :foo ?m } UNION { SERVICE two:sparql { ?k :called ?name } } } FILTER(BOUND(?k))
        * | 3 | CALLED { SERVICE two:sparql { ?k :called ?name } ?s :age 3 } FILTER(BOUND(?k))
        * | 3 | CALLED { ?s :age 3 SERVICE two:sparql { ?k :called ?name } } FILTER(BOUND(?k))
        # though the part beside it does,
        A | 1 | CALLED { SELECT ?name { ?s :age 3 OPTIONAL { ?s :name ?name } SERVICE two:sparql { ?y :called ?name } } }
        # and so does one that has it, also with blank nodes in it.
        A | 1 | ?s :name ?name SERVICE two:sparql { ?y :called ?name FILTER(isBlank(?y)) } CALLED
        A | 1 | SERVICE two:sparql { ?y :called ?name , ?k } CALLED OPTIONAL { ?t :foo ?k } FILTER(?k = 'A')
        A B C | 3 | SERVICE two:sparql { ?y :called ?name OPTIONAL { ?y :called ?k FILTER(isBlank(?y)) } }
            CALLED OPTIONAL { ?t :age 3 ; :name ?k } FILTER(?k = 'A')
        # A server that is down gives one empty row.
        A B C | 3 | ?s :name ?name { SERVICE SILENT down:sparql { ?x :called ?name } FILTER(!BOUND(?name)) }
        ",
    );
}

#[test]
fn a_value_from_outside_is_none_inside() {
    check(
        "
        A B C | 9 | ?q :age ?n { ?s :name ?name CALLED FILTER(!BOUND(?n)) }
        A B C | 9 | ?q :age ?n { ?s :name ?name CALLED OPTIONAL { ?x :foo ?n } FILTER(!BOUND(?n)) }
        A B C | 9 | ?q :age ?n { ?s :name ?name CALLED OPTIONAL { ?x :foo ?n } MINUS { ?k :age ?n } }
        A B C | 9 | ?q :age ?n { ?s :name ?name
            OPTIONAL { CALLED OPTIONAL { ?x :foo ?n } FILTER(!BOUND(?n)) } }
        A B C | 9 | ?q :age ?n { { ?s :name ?name } UNION { ?s :name ?name ; :foo ?n } CALLED
            FILTER(!BOUND(?n)) }
        A B | 3 | ?q :age ?n { VALUES (?name ?n) { ('A' UNDEF) ('B' 5) } CALLED FILTER(!BOUND(?n)) }
        A B C | 9 | ?q :age ?n { { SELECT ?name { ?s :name ?name ; :age ?n } } CALLED FILTER(!BOUND(?n)) }
        A B C | 9 | ?q :age ?n { { ?s :name ?name BIND(?name + 1 AS ?n) } CALLED FILTER(!BOUND(?n)) }
        A B C | 9 | ?q :age ?n { { ?s :name ?name BIND(?k AS ?n) } CALLED FILTER(!BOUND(?n)) }
        A B C | 9 | ?q :age ?n { ?s :name ?name OPTIONAL { ?s :foo ?n } LATERAL { CALLED FILTER(!BOUND(?n)) } }
        # Here nobody has one.
        C | 1 | ?s :name ?name OPTIONAL { ?s :age ?k FILTER(?k < 6) } CALLED FILTER(!BOUND(?k))
        # What comes later is not known yet.
        A B C | 1 | ?s :name ?name CALLED OPTIONAL { ?s :age ?n } FILTER(?n = 5)
        A B C | 1 | ?s :name ?name CALLED LATERAL { ?s :age ?n } FILTER(?n = 5)
        ",
    );
}

#[test]
fn a_bind_stands_for_its_expression() {
    check(
        "
        C | 1 | ?s :name ?own BIND(?own AS ?name) CALLED FILTER(?name > 'B')
        C | 1 | { ?s :name ?name CALLED BIND(?name AS ?own) } FILTER(?own > 'B')
        B | 1 | { ?s :name ?name CALLED BIND(?x AS ?m) } FILTER(?name = 'B')
        A B C | 2 | { ?s :name ?name CALLED BIND(?x AS ?m) } FILTER(?m != :y)
        A B | 2 | { ?s :name ?name CALLED BIND(?s AS ?m) FILTER(?m != :c) }
        # In it, a value from outside is none.
        A B C | 9 | ?q :age ?n { ?s :name ?name CALLED BIND(BOUND(?n) AS ?m) } FILTER(!?m)
        A B C | 3 | ?q :age ?n { ?s :name ?name CALLED BIND(BOUND(?n) AS ?m) } FILTER(?m || ?n = 5)
        A B C | 9 | ?q :age ?n { ?s :name ?name CALLED OPTIONAL { ?x :foo ?n } BIND(BOUND(?n) AS ?m) }
            FILTER(!?m)
        B | 1 | ?s :name ?name ; :age ?n LATERAL { CALLED BIND(?n = 5 AS ?m) FILTER(?m) }
        A B C | 9 | ?q :age ?n LATERAL
            { { ?s :name ?name BIND(?n AS ?k) } LATERAL { CALLED BIND(BOUND(?k) AS ?m) FILTER(?m) } }
        # The variable can have its value from another part, above all if the expression is an error.
        A B C | 1 | ?m :age 5 { ?s :name ?name CALLED BIND(?s AS ?m) FILTER(?m != :c) }
        A B C | 3 | ?q :age ?v { ?s :name ?name CALLED BIND(?k + 1 AS ?v) } FILTER(?v = 5)
        A B C | 3 | ?q :age 5 OPTIONAL { ?q :age ?v } { ?s :name ?name CALLED BIND(?k + 1 AS ?v) } FILTER(?v = 5)
        A B C | 3 | ?q :age 5 { ?s :name ?name CALLED BIND(?k + 1 AS ?v) } OPTIONAL { ?q :age ?v } FILTER(?v = 5)
        A B C | 3 | ?q :age 5 { ?s :name ?name CALLED BIND(?k + 1 AS ?v) } LATERAL { ?q :age ?v } FILTER(?v = 5)
        # Inside, it has none.
        A | 1 | ?q :age ?m { { ?s :name ?name CALLED FILTER(?m = 5 || ?name = 'A') } BIND(5 AS ?m) }
        A B C | 3 | ?q :age ?m { { ?s :name ?name CALLED FILTER(!BOUND(?m)) } BIND(5 AS ?m) }
        # These need the variable itself.
        A B C | 3 | { ?s :name ?name CALLED BIND(?name AS ?m) } FILTER(BOUND(?m))
        A B C | 1 | { ?s :name ?name CALLED BIND(?name AS ?m) }
            FILTER NOT EXISTS { ?k :name ?m FILTER(?m > 'A') }
        B C | 2 | ?s :name ?name BIND(EXISTS { CALLED } AS ?there) FILTER(?s != :a)
        A B C | 3 | ?s :name ?name BIND(EXISTS { CALLED } AS ?there) FILTER(?there)
        ",
    );
}

#[test]
fn a_row_for_an_optional_matters_even_if_it_fits_nothing_else() {
    check(
        "
        A B C | 3 | ?s :name ?name OPTIONAL { CALLED FILTER(?x != :y) }
        A | 1 | ?s :name ?name OPTIONAL { CALLED } FILTER(?name = 'A')
        B | 3 | ?s :name ?name ; :age ?n OPTIONAL { CALLED FILTER(?n = 5) }
        * | 0 | VALUES ?name { 'Z' } { ?s :age 3 OPTIONAL { CALLED } }
        * | 0 | VALUES ?name { 'Z' } { ?s :age 3 OPTIONAL { ?s :foo ?name } OPTIONAL { CALLED } }
        A B C | 0 | { ?s :age 3 OPTIONAL { CALLED ?k :name ?name } } FILTER(!BOUND(?k))
        A B C | 1 | { ?s :name ?name OPTIONAL { CALLED BIND(?name AS ?m) } }
            FILTER(COALESCE(?m, 'A') = 'A')
        B | 3 | ?s :name ?name OPTIONAL { { ?s :age ?n CALLED } UNION { ?s :age ?m } FILTER(?n = 5) }
        B | 3 | ?s :name ?name OPTIONAL { ?s :age ?n FILTER(?n = 5 && EXISTS { CALLED }) }
        B | 3 | ?s :name ?name BIND(BNODE() AS ?k)
            OPTIONAL { ?s :age ?n FILTER(?n = 5 && EXISTS { CALLED }) }
        A B C | 1 | ?q :age ?v { ?s :name ?name OPTIONAL { CALLED ?s :age ?v } } FILTER(?v = 5)
        A B C | 0 | ?s :name ?name MINUS { CALLED }
        - | 3 | ?s :name ?name MINUS { CALLED ?x :born ?n }
        * | 0 | VALUES ?name { 'Z' } { ?s :age 3 MINUS { ?s :name ?k CALLED } }
        * | 0 | VALUES ?name { 'Z' }
            { { ?s :age 3 OPTIONAL { ?s :foo ?name } } LATERAL { ?s :age ?n OPTIONAL { CALLED } } }
        ",
    );
}

#[test]
fn an_exists_has_the_row_around_it() {
    check(
        "
        A | 1 | ?s :name ?name ; :age 3 FILTER EXISTS { CALLED }
        B | 0 | ?s :name ?name FILTER(?name = 'B' && NOT EXISTS { CALLED })
        B | 1 | ?s :name ?name ; :age ?n FILTER EXISTS { CALLED FILTER(?n = 5) }
        A B C | 1 | ?s :name ?name ; :age ?n FILTER EXISTS { { ?q :name ?k FILTER(?n = 5) } CALLED }
        # It is on both sides of a MINUS.
        * | 4 | CALLED FILTER NOT EXISTS { MINUS { :a :age 3 } }
        * | 4 | CALLED FILTER NOT EXISTS
            { { :a :age 3 OPTIONAL { :a :foo ?k } } MINUS { :a :age 3 OPTIONAL { :a :foo ?k } } }
        * * | 4 | CALLED { SERVICE one:sparql { ?y :born 3 } FILTER NOT EXISTS { MINUS { :a :age 3 } } }
        A | 1 | ?s :name ?name CALLED FILTER NOT EXISTS { ?s :age ?n MINUS { ?s :age 3 } }
        B C | 2 | ?s :name ?name CALLED MINUS { ?s :age 3 MINUS { :a :age 3 } }
        ",
    );
}

#[test]
fn a_lateral_has_the_row_before_it() {
    check(
        "
        C | 1 | ?s :age 7 ; :name ?name LATERAL { CALLED }
        B | 1 | ?s :name ?name ; :age ?n LATERAL { CALLED FILTER(?n = 5) }
        B | 1 | ?s :name ?name ; :age 5 LATERAL { OPTIONAL { CALLED } }
        # A part that needs that row says nothing alone.
        A B C | 1 | ?s :name ?name LATERAL
            { { ?t :age 7 OPTIONAL { ?s :age ?n } } LATERAL { CALLED } FILTER(?n = 5) }
        A B C | 1 | ?s :name ?name LATERAL
            { { ?t :age 7 OPTIONAL { ?s :age ?n } } LATERAL { CALLED FILTER(?n = 5) } }
        A B C | 1 | ?s :name ?name LATERAL
            { { ?t :age 7 OPTIONAL { ?s :age ?n } } OPTIONAL { CALLED } FILTER(?n = 5) }
        A B C | 3 | ?s :name ?name ; :age ?n LATERAL { CALLED MINUS { ?k :name ?name FILTER(!BOUND(?n)) } }
        A B C | 3 | ?s :name ?name ; :age ?n LATERAL
            { { ?q :name ?name MINUS { ?q :name ?name FILTER(!BOUND(?n)) } } CALLED }
        A B C | 1 | ?s :name ?name ; :age ?n LATERAL { { ?q :name ?name BIND(?n = 5 AS ?m) } CALLED FILTER(?m) }
        A B C | 3 | ?s :age ?n LATERAL { { SELECT ?name ?n { ?q :name ?name FILTER(?n = 5) } } CALLED }
        A B C | 3 | ?t :age 7 LATERAL { ?s :name ?name CALLED MINUS { ?s :age 3 MINUS { :a :age 3 } } }
        A B C | 3 | ?t :age 7 LATERAL { { ?s :name ?name MINUS { ?s :age 3 MINUS { :a :age 3 } } } CALLED }
        A B C | 3 | ?s :name ?name LATERAL
            { { ?q :name ?name OPTIONAL { ?q :age ?n } FILTER(BOUND(?n)) } CALLED }
        A B C | 3 | ?s :name ?name LATERAL
            { { ?q :name ?name OPTIONAL { ?q :age ?k } MINUS { ?q :name ?m VALUES ?k { 1 } } } CALLED }
        # A path of no steps finds also what is not in the graph.
        D | 1 | VALUES ?name { 'D' } LATERAL { ?name :p* ?k CALLED }
        # A part that has all of its own values does.
        B C | 2 | ?s :name ?name LATERAL { { ?q :name ?name ; :age ?n FILTER(?name > 'A') } CALLED }
        B C | 2 | ?s :name ?name LATERAL { { ?q :name ?name BIND(?name > 'A' AS ?m) } CALLED FILTER(?m) }
        B C | 2 | ?s :name ?name LATERAL { { ?q :name ?name MINUS { ?q :age 3 } } CALLED }
        A B | 2 | ?s :name ?name LATERAL { { GRAPH :g { ?q :name ?name OPTIONAL { ?q :foo ?s } } } CALLED }
        A | 1 | ?s :name ?name LATERAL { SERVICE two:sparql { ?y :called ?name FILTER(isBlank(?y)) } CALLED }
        # It is worked out again for each row.
        A B C | 3 | ?s :name ?name LATERAL { { SELECT ?name { ?q :name ?name } LIMIT 1 } CALLED }
        ",
    );
}

#[test]
fn a_subselect_has_variables_of_its_own() {
    check(
        "
        A | 1 | { SELECT ?s { ?s :name ?name CALLED } } ?s :age 3
        A B C | 3 | { SELECT ?x { ?s :name ?name CALLED } } BIND('A' AS ?name)
        A B C | 3 | ?q :age 3 ; :name ?name { SELECT ?x { ?s :name ?name CALLED } }
        A B C | 3 | ?q :name ?name { SELECT ?x { ?s :name ?name CALLED } } FILTER(?name = 'A')
        C | 1 | ?n :age 7 LATERAL
            { SELECT ?name ?x { ?s :name ?name CALLED MINUS { ?s :age ?n FILTER(?n < 6) } } }
        A B C | 9 | ?n :age 7 LATERAL
            { SELECT ?name { ?q :age ?n { ?s :name ?name CALLED FILTER(!BOUND(?n)) } } }
        C | 1 | ?n :age 7 LATERAL { CALLED
            { SELECT ?name { ?q :name ?name OPTIONAL { ?q :age ?n FILTER(?n < 6) } FILTER(!BOUND(?n)) } } }
        C | 1 | ?s :name ?name OPTIONAL { ?s :age ?k FILTER(?k < 6) } CALLED
            { SELECT ?name { ?q :name ?name OPTIONAL { SERVICE two:sparql { ?k :called ?name } } } }
            FILTER(!BOUND(?k))
        C | 3 | ?q :age ?n { { SELECT ?name ?m
            { ?s :name ?name OPTIONAL { ?s :age ?n FILTER(?n < 6) } CALLED BIND(BOUND(?n) AS ?m) } } FILTER(!?m) }
        # What stands outside of a LIMIT says nothing about the rows inside,
        C | 1 | { SELECT ?name { ?s :name ?name } ORDER BY DESC(?name) LIMIT 1 } CALLED
        A B C | 0 | { SELECT ?name { ?s :name ?name CALLED } ORDER BY DESC(?name) LIMIT 1 } FILTER(?name < 'C')
        # but for a value that all of them have.
        B | 1 | ?s :name ?name ; :age 5 LATERAL { SELECT ?name ?x { CALLED } ORDER BY ?x LIMIT 1 }
        # All rows of a group matter.
        B | 1 | { SELECT ?name (COUNT(?x) AS ?n) { ?s :name ?name CALLED } GROUP BY ?name } FILTER(?name = 'B')
        A B C | 3 | { SELECT ?name (COUNT(?x) AS ?n) { ?s :name ?name CALLED } GROUP BY ?name } FILTER(?n = 1)
        A B C | 3 | { SELECT ?name { ?s :name ?name CALLED } GROUP BY ?name HAVING(COUNT(?x) > 0) }
        A B C | 1 | { SELECT (COUNT(?x) AS ?n) { ?s :name ?name CALLED } } BIND('A' AS ?name)
        A B C | 3 | ?s :name ?name CALLED { SELECT ?name (COUNT(?y) AS ?n)
            { ?q :name ?name SERVICE two:sparql { ?y :called ?name } } GROUP BY ?name } FILTER(?n = 1)
        A B C | 3 | ?s :name ?name CALLED
            { SELECT (COUNT(?y) AS ?n) { ?q :foo ?k SERVICE two:sparql { ?y :called ?k } } }
        A B C | 3 | { SELECT ?s { ?s :name ?name } ORDER BY EXISTS { CALLED } }
        A B C | 1 | { SELECT (COUNT(IF(EXISTS { CALLED }, 1, 1/0)) AS ?n) { ?s :name ?name } }
        ",
    );
}

#[test]
fn a_graph_has_statements_of_its_own() {
    check(
        "
        - | 0 | GRAPH :none { ?s :name ?name CALLED }
        A B D | 3 | GRAPH :g { ?s :name ?name CALLED }
        <http://example.org/g> <http://example.org/h> | 0 | GRAPH ?name { CALLED }
        A D | 2 | GRAPH :g { ?s :name ?name CALLED FILTER EXISTS { ?s :old 3 } }
        B | 1 | GRAPH :g { ?s :name ?name CALLED MINUS { ?s :old 3 } }
        A B D | 2 | GRAPH :g { ?s :name ?name CALLED BIND(EXISTS { ?s :old 3 } AS ?m) } FILTER(?m)
        A D | 2 | GRAPH ?g { ?s :name ?name CALLED FILTER EXISTS { ?s :old 3 } }
        B C D | 3 | GRAPH ?g { ?s :name ?name CALLED MINUS { ?s :old 3 } }
        B C D | 4 | GRAPH ?g { { SELECT ?name ?x { ?s :name ?name CALLED } } FILTER(?name > 'A') }
        # The graph is no common variable for a MINUS.
        A B C D | 5 | GRAPH ?g { ?s :name ?name CALLED MINUS { ?k :old 3 } }
        A B C D | 5 | GRAPH ?g { ?s :name ?name CALLED MINUS { ?k :old 3 OPTIONAL { ?k :foo ?name } } }
        # Inside, its variable has no value.
        A B C D | 5 | GRAPH ?g { ?s :name ?name CALLED FILTER(IF(EXISTS { ?s :old 3 }, !BOUND(?g), true)) }
        A B C D | 5 | GRAPH ?g { ?s :name ?name CALLED BIND(BOUND(?g) AS ?m) } FILTER(!?m)
        A B C D | 5 | GRAPH ?g { SELECT ?name ?x { ?g :name ?name CALLED } }
        * | 0 | GRAPH ?name { ?s :old ?n OPTIONAL { CALLED } }
        * | 2 | GRAPH ?name { ?s :old ?n FILTER EXISTS { CALLED } }
        A D | 2 | GRAPH ?n { SELECT ?name (SAMPLE(?k) AS ?n)
            { ?s :name ?name ; :old ?n CALLED BIND(:g AS ?k) } GROUP BY ?name }
        # A SELECT that hides the graph does not say which one it is.
        * | 4 | GRAPH ?g { SELECT ?x ?name { CALLED FILTER NOT EXISTS { ?s :old 3 } } }
        A B C | 3 | ?s :name ?name LATERAL
            { GRAPH ?g { SELECT ?name ?x { CALLED FILTER NOT EXISTS { ?k :name ?name } } } }
        A B C D | 3 | GRAPH ?g
            { { SELECT ?name ?s ?x { ?s :name ?name CALLED } } FILTER NOT EXISTS { ?s :old 3 } }
        A B C D | 3 | GRAPH ?g { { SELECT ?name ?s ?x { ?s :name ?name CALLED } } MINUS { ?s :old 3 } }
        A B D | 3 | VALUES ?g { :g :h } { GRAPH ?g { ?s :name ?name CALLED } FILTER(?g = :g) }
        # Two graphs whose variables have a value of their own inside.
        D | 5 | GRAPH ?g { ?s :name ?name OPTIONAL { ?g :name ?k
            GRAPH ?h { ?q :name ?name . :c :name ?m OPTIONAL { ?h :name ?n CALLED } } FILTER EXISTS { ?s :old 3 } } }
        # A part that is worked out first stays in its graph. If this is any one, nothing is.
        D | 1 | GRAPH :g { { SELECT ?name { ?s :name ?name } ORDER BY DESC(?name) LIMIT 1 } CALLED }
        A B C D | 2 | GRAPH ?g { { SELECT ?name { ?s :name ?name } ORDER BY DESC(?name) LIMIT 1 } CALLED }
        ",
    );
}

#[test]
fn what_would_differ_the_next_time_rules_nothing_out() {
    let names: Vec<_> = ('A'..='T').map(|name| name.to_string()).collect();
    let list = format!("VALUES ?name {{ '{}' }}", names.join("' '"));
    for pattern in [
        "LIST CALLED FILTER(RAND() < 0.5)",
        "LIST CALLED FILTER(STRUUID() < '8')",
        "LIST CALLED FILTER(STR(UUID()) < 'urn:uuid:8')",
        "?t :age 7 LATERAL { LIST CALLED MINUS { LIST FILTER(isBlank(BNODE())) } }",
        "?t :age 7 LATERAL { LIST CALLED MINUS { SELECT (SAMPLE(?k) AS ?name) { VALUES ?k { 'A' 'B' } } } }",
        "{ LIST CALLED BIND(RAND() < 0.5 AS ?m) } FILTER(?m)",
        "?t :age 7 LATERAL { { LIST FILTER(RAND() < 0.5) } CALLED }",
        "?t :age 7 LATERAL { LIST CALLED MINUS { LIST FILTER(RAND() < 0.5) } }",
    ] {
        let world = world(THERE, SECOND);
        let called = "SERVICE one:sparql { ?x :called ?name }";
        let pattern = pattern.replace("CALLED", called).replace("LIST", &list);
        let query = format!("SELECT * {{ {pattern} }}");
        ask(&world, HERE, &query, granted(&[(ONE, &["name"])])).unwrap();
        assert_eq!(values(&sent(&world)[0].1), names, "{query}");
    }
}
