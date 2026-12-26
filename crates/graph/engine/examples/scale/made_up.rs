//! People, documents and places that don't exist. The same size gives the same text.

use std::fmt::Write;

pub const PROLOGUE: &str = "PREFIX e: <https://data.example/terms/> \
    PREFIX dct: <http://purl.org/dc/terms/> PREFIX foaf: <http://xmlns.com/foaf/0.1/> \
    PREFIX xsd: <http://www.w3.org/2001/XMLSchema#> ";

pub const QUERIES: [(&str, &str); 16] = [
    ("count everything", "SELECT (COUNT(*) AS ?n) { ?s ?p ?o }"),
    (
        "count the different authors",
        "SELECT (COUNT(DISTINCT ?p) AS ?n) { ?d dct:creator ?p }",
    ),
    (
        "one thing",
        "SELECT * { <https://data.example/person/77> ?p ?o }",
    ),
    (
        "two hops, count",
        "SELECT (COUNT(*) AS ?n) { ?a foaf:knows ?b . ?b foaf:knows ?c }",
    ),
    (
        "join from the rarest pattern, count",
        "SELECT (COUNT(*) AS ?n) { ?d a e:Document . ?d dct:creator ?p . ?p e:award ?w }",
    ),
    (
        "path of any length, count",
        "SELECT (COUNT(*) AS ?n) { <https://data.example/document/50000> dct:references+ ?d }",
    ),
    (
        "group, count and average",
        "SELECT ?v (COUNT(*) AS ?n) (AVG(?y) AS ?a) { ?d e:venue ?v ; e:year ?y } GROUP BY ?v",
    ),
    (
        "filter on a number, count",
        "SELECT (COUNT(*) AS ?n) { ?d e:year ?y FILTER(?y >= 2015) }",
    ),
    (
        "filter on a text, count",
        "SELECT (COUNT(*) AS ?n) { ?d dct:title ?t FILTER(CONTAINS(?t, \"river\")) }",
    ),
    (
        "filter on a class, count",
        "SELECT (COUNT(*) AS ?n) { ?d a ?t FILTER(?t = e:Map) }",
    ),
    (
        "who has the name of a person",
        "SELECT ?p { { SELECT ?n { ?x foaf:name ?n } LIMIT 1 } ?p foaf:name ?m FILTER(?m = ?n) }",
    ),
    (
        "equal names of any two, count",
        "SELECT (COUNT(*) AS ?n) { ?a foaf:name ?x . ?b foaf:name ?y FILTER(?x = ?y) }",
    ),
    (
        "equal names of any two in small letters, count",
        "SELECT (COUNT(*) AS ?n) { ?a foaf:name ?x . ?b foaf:name ?y FILTER(LCASE(?x) = LCASE(?y)) }",
    ),
    (
        "equal computed numbers, count",
        "SELECT (COUNT(*) AS ?n) { ?p e:award ?w . ?d e:year ?y FILTER(?y - 1900 = xsd:integer(?w)) }",
    ),
    (
        "sort, first 100",
        "SELECT ?d ?t { ?d dct:title ?t } ORDER BY ?t LIMIT 100",
    ),
    (
        "count by graph",
        "SELECT ?g (COUNT(*) AS ?n) { GRAPH ?g { ?s ?p ?o } } GROUP BY ?g",
    ),
];

/// Of three properties and a class. The last statement is wrong.
pub const VOCABULARY: &str = r#"
<https://data.example/terms/year> <http://www.w3.org/2000/01/rdf-schema#range> <http://www.w3.org/2001/XMLSchema#integer> .
<http://xmlns.com/foaf/0.1/name> <http://www.w3.org/2000/01/rdf-schema#range> <http://www.w3.org/2001/XMLSchema#string> .
<http://purl.org/dc/terms/title> <http://www.w3.org/2000/01/rdf-schema#range> <http://www.w3.org/1999/02/22-rdf-syntax-ns#langString> .
<https://data.example/terms/Article> <http://www.w3.org/2000/01/rdf-schema#subClassOf> <https://data.example/terms/Document> .
<https://data.example/document/5> <https://data.example/terms/year> "soon" .
"#;

const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const RDFS: &str = "http://www.w3.org/2000/01/rdf-schema#";
const XSD: &str = "http://www.w3.org/2001/XMLSchema#";
const DCT: &str = "http://purl.org/dc/terms/";
const FOAF: &str = "http://xmlns.com/foaf/0.1/";
const HERE: &str = "https://data.example";
const WORDS: [&str; 40] = [
    "a", "about", "and", "archive", "bridge", "census", "city", "coast", "early", "field", "flood",
    "for", "forest", "from", "garden", "harbour", "history", "in", "island", "language", "late",
    "letters", "map", "market", "measured", "mill", "music", "north", "of", "on", "railway",
    "river", "road", "school", "song", "stone", "survey", "the", "valley", "winter",
];

pub struct Random(pub u64);

impl Random {
    /// SplitMix64.
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn below(&mut self, end: usize) -> usize {
        (self.next() % end.max(1) as u64) as usize
    }

    /// Low numbers come up far more often than high ones.
    fn popular(&mut self, end: usize) -> usize {
        let at = (self.next() >> 11) as f64 / (1_u64 << 53) as f64;
        (at * at * at * end as f64) as usize
    }
}

fn words(random: &mut Random, count: usize) -> String {
    let words: Vec<&str> = (0..count)
        .map(|_| WORDS[random.below(WORDS.len())])
        .collect();
    words.join(" ")
}

/// What is said so far, and the graph for what comes next.
struct Said {
    text: String,
    graph: String,
}

impl Said {
    fn say(&mut self, subject: &str, property: &str, object: &str) {
        let graph = &self.graph;
        let _ = writeln!(self.text, "{subject} <{property}> {object}{graph} .");
    }
}

fn person(said: &mut Said, random: &mut Random, at: usize, people: usize) {
    let person = format!("<{HERE}/person/{at}>");
    let mut say = |property: &str, object: String| said.say(&person, property, &object);
    say(&format!("{RDF}type"), format!("<{FOAF}Person>"));
    say(
        &format!("{FOAF}name"),
        format!("\"{} {at}\"", words(random, 2)),
    );
    for _ in 0..2 {
        let other = random.below(people);
        say(&format!("{FOAF}knows"), format!("<{HERE}/person/{other}>"));
    }
    if at % 5_000 == 17 {
        say(&format!("{HERE}/terms/award"), format!("\"{at}\""));
    }
}

fn document(said: &mut Said, random: &mut Random, at: usize, people: usize) {
    let document = format!("<{HERE}/document/{at}>");
    let mut say = |property: &str, object: String| said.say(&document, property, &object);
    let kind = ["Article", "Book", "Report", "Map", "Letter"][random.popular(5)];
    say(&format!("{RDF}type"), format!("<{HERE}/terms/Document>"));
    say(&format!("{RDF}type"), format!("<{HERE}/terms/{kind}>"));
    let count = 4 + random.below(6);
    say(
        &format!("{DCT}title"),
        format!("\"{} {at}\"@en", words(random, count)),
    );
    for _ in 0..1 + random.below(2) {
        let author = random.popular(people);
        say(
            &format!("{DCT}creator"),
            format!("<{HERE}/person/{author}>"),
        );
    }
    let year = 1900 + random.below(125);
    say(
        &format!("{HERE}/terms/year"),
        format!("\"{year}\"^^<{XSD}integer>"),
    );
    let venue = random.popular(2_000);
    say(
        &format!("{HERE}/terms/venue"),
        format!("<{HERE}/venue/{venue}>"),
    );
    for _ in 0..1 + random.below(3) {
        let other = random.below(at + 1);
        say(
            &format!("{DCT}references"),
            format!("<{HERE}/document/{other}>"),
        );
    }
    let detail = random.popular(300);
    say(
        &format!("{HERE}/terms/detail{detail}"),
        format!("\"{}\"", random.below(50)),
    );
    if random.below(10) == 0 {
        let count = 60 + random.below(200);
        say(
            &format!("{DCT}abstract"),
            format!("\"{} {at}\"@en", words(random, count)),
        );
    }
    if random.below(10) == 0 {
        let subject = format!("<{HERE}/venue/{}>", random.below(2_000));
        let (by, day) = (random.popular(people), 1 + random.below(28));
        let when = format!("2024-05-{day:02}T00:00:{:02}Z", random.below(60));
        let (note, about) = (format!("_:r{at}"), format!("{DCT}subject"));
        said.say(&document, &about, &subject);
        let what = format!("<<( {document} <{about}> {subject} )>>");
        said.say(&note, &format!("{RDF}reifies"), &what);
        said.say(
            &note,
            &format!("{DCT}creator"),
            &format!("<{HERE}/person/{by}>"),
        );
        said.say(
            &note,
            &format!("{DCT}created"),
            &format!("\"{when}\"^^<{XSD}dateTime>"),
        );
    }
}

/// A person and a document at a time, about twelve statements, until there are `size` of them.
pub fn nquads(size: usize) -> String {
    let mut random = Random(size as u64);
    let mut said = Said {
        text: String::with_capacity(size * 130),
        graph: String::new(),
    };
    let mut lines = 0;
    for at in 0.. {
        let start = said.text.len();
        said.graph = match random.below(10) {
            0 => format!(" <{HERE}/graph/{}>", random.popular(200)),
            _ => String::new(),
        };
        person(&mut said, &mut random, at, size / 12);
        document(&mut said, &mut random, at, size / 12);
        let ends = said.text[start..]
            .match_indices('\n')
            .map(|(at, _)| start + at + 1);
        if let Some(end) = ends.clone().nth(size - lines - 1) {
            said.text.truncate(end);
            break;
        }
        lines += ends.count();
    }
    said.text
}

/// A tree of classes, half as many properties, half of these with a datatype as their range, and ten things for each
/// class. One in a thousand properties has a value of the wrong datatype.
pub fn with_classes(classes: usize) -> String {
    let mut random = Random(classes as u64);
    let mut said = Said {
        text: String::new(),
        graph: String::new(),
    };
    let class = |at: usize| format!("<{HERE}/class/{at}>");
    let property = |at: usize| format!("{HERE}/property/{at}");
    let (is, under) = (format!("{RDF}type"), format!("{RDFS}subClassOf"));
    for at in 1..classes {
        said.say(&class(at), &under, &class(random.below(at)));
    }
    let kinds = [
        ("string", "text"),
        ("integer", "12"),
        ("date", "2026-12-24"),
        ("boolean", "true"),
    ];
    let properties = classes / 2;
    let range = |at: usize| kinds.get(at % 8);
    for at in 0..properties {
        let name = format!("<{}>", property(at));
        said.say(
            &name,
            &format!("{RDFS}domain"),
            &class(random.below(classes)),
        );
        let range = match range(at) {
            Some((kind, _)) => format!("<{XSD}{kind}>"),
            None => class(random.below(classes)),
        };
        said.say(&name, &format!("{RDFS}range"), &range);
        if at > 100 && random.below(3) == 0 {
            // One of the same kind.
            let above = at % 8 + 8 * random.below(at / 8);
            said.say(
                &name,
                &format!("{RDFS}subPropertyOf"),
                &format!("<{}>", property(above)),
            );
        }
    }
    for at in 0..classes * 10 {
        let thing = format!("<{HERE}/thing/{at}>");
        said.say(&thing, &is, &class(random.below(classes)));
        for _ in 0..2 {
            let its = random.below(properties);
            let value = match range(its) {
                Some(_) if at % 1_000 == 0 => "\"wrong\"@en".to_owned(),
                Some((kind, text)) => format!("\"{text}\"^^<{XSD}{kind}>"),
                None => format!("<{HERE}/thing/{}>", random.below(classes * 10)),
            };
            said.say(&thing, &property(its), &value);
        }
    }
    said.text
}
