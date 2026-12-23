use oxiri::{Iri, IriRef};

pub(crate) fn scheme(value: &str) -> Option<&str> {
    let (scheme, _) = value.split_once(':')?;
    let mut bytes = scheme.bytes();
    let starts = bytes.next()?.is_ascii_alphabetic();
    let continues =
        bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.'));
    (starts && continues).then_some(scheme)
}

pub(crate) fn is_iri(value: &str) -> bool {
    scheme(value).is_some() && !value.contains(char::is_whitespace)
}

pub(crate) fn is_blank(value: &str) -> bool {
    value.starts_with("_:")
}

pub(crate) fn split_compact(value: &str) -> Option<(&str, &str)> {
    value
        .split_once(':')
        .filter(|(prefix, _)| !prefix.is_empty())
}

pub(crate) fn ends_as_prefix(iri: &str) -> bool {
    iri.ends_with([':', '/', '?', '#', '[', ']', '@'])
}

pub(crate) fn resolve(base: &str, reference: &str) -> String {
    Iri::parse_unchecked(base)
        .resolve_unchecked(&IriRef::parse_unchecked(reference))
        .into_inner()
}

pub(crate) fn relativize(base: &str, iri: &str) -> Option<String> {
    let from = Iri::parse_unchecked(base);
    let to = Iri::parse_unchecked(iri);
    if from.scheme() != to.scheme() || from.authority() != to.authority() {
        return None;
    }
    let tail = &iri[iri.len() - tail_length(to.query(), to.fragment())..];
    let tail_is_enough = from.path() == to.path()
        && (to.query().is_some() || (from.query().is_none() && to.fragment().is_some()));
    let mut candidates = tail_is_enough
        .then(|| tail.to_owned())
        .into_iter()
        .chain([format!("{}{tail}", relative_path(from.path(), to.path()))]);
    candidates.find(|candidate| resolve(base, candidate) == iri)
}

fn tail_length(query: Option<&str>, fragment: Option<&str>) -> usize {
    query.map_or(0, |query| query.len() + 1) + fragment.map_or(0, |fragment| fragment.len() + 1)
}

fn relative_path(from: &str, to: &str) -> String {
    let directory = &from[..from.rfind('/').map_or(0, |slash| slash + 1)];
    let shared = directory
        .split_inclusive('/')
        .zip(to.split_inclusive('/'))
        .take_while(|(left, right)| left == right)
        .map(|(left, _)| left.len())
        .sum::<usize>();
    let climbs = directory[shared..].matches('/').count();
    let rest = &to[shared..];
    let mut path = "../".repeat(climbs);
    let confusable = climbs == 0
        && (rest.is_empty()
            || rest.starts_with('/')
            || rest
                .split('/')
                .next()
                .is_some_and(|segment| segment.contains(':')));
    if confusable {
        path.push_str("./");
    }
    path.push_str(rest);
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_relative_reference_always_resolves_back() {
        let bases = [
            "http://a.example/b/c/d.html",
            "http://a.example/b/c/",
            "http://a.example/b/c/d?q=1",
            "http://a.example/b/c/d?q=1#f",
            "http://a.example",
            "http://a.example/",
            "urn:a:b",
            "file:///x/y",
        ];
        let targets = [
            "http://a.example/b/c/d.html",
            "http://a.example/b/c/d.html#part",
            "http://a.example/b/c/d.html?q=2",
            "http://a.example/b/c/d?q=1",
            "http://a.example/b/c/d?q=1#g",
            "http://a.example/b/c/",
            "http://a.example/b/",
            "http://a.example/b",
            "http://a.example/",
            "http://a.example",
            "http://a.example//double",
            "http://a.example/b/c/x:y",
            "http://a.example/b/c/@type",
            "http://other.example/b",
            "https://a.example/b/c/d.html",
            "urn:a:c",
            "file:///x/z",
            "file:///x/y/z",
        ];
        for base in bases {
            for target in targets {
                if let Some(relative) = relativize(base, target) {
                    assert_eq!(resolve(base, &relative), target, "{relative} from {base}");
                    assert!(!is_iri(&relative), "{relative} from {base}");
                }
            }
        }
    }

    #[test]
    fn the_suite_spellings_are_kept() {
        let base = "https://w3c.github.io/json-ld-api/tests/compact/0066-in.jsonld";
        let cases = [
            (
                "https://w3c.github.io/json-ld-api/tests/compact/link",
                "link",
            ),
            (
                "https://w3c.github.io/json-ld-api/tests/compact/0066-in.jsonld#fragment-works",
                "#fragment-works",
            ),
            (
                "https://w3c.github.io/json-ld-api/tests/compact/0066-in.jsonld?query=works",
                "?query=works",
            ),
            ("https://w3c.github.io/json-ld-api/tests/", "../"),
            ("https://w3c.github.io/json-ld-api/", "../../"),
            (
                "https://w3c.github.io/json-ld-api/parent#fragment",
                "../../parent#fragment",
            ),
            ("https://w3c.github.io/absolute", "../../../absolute"),
        ];
        for (iri, relative) in cases {
            assert_eq!(relativize(base, iri).as_deref(), Some(relative));
        }
    }

    #[test]
    fn schemes_are_recognised() {
        assert_eq!(scheme("http://a"), Some("http"));
        assert_eq!(scheme("a+b-c.d:x"), Some("a+b-c.d"));
        assert_eq!(scheme("_:b0"), None);
        assert_eq!(scheme("1a:b"), None);
        assert_eq!(scheme("no colon"), None);
        assert!(!is_iri("http://a b"));
    }
}
