use std::fmt::Write as _;
use std::path::PathBuf;

#[path = "src/profile/rdfs/identity.rs"]
mod rdfs_identity;

const CORE: &str = "src/profile/core/pack.toml";
const ALIGNMENT: &str = "src/profile/alignment/pack.toml";
const RDFS: &str = "src/profile/rdfs/rules.srl";
const NS: &str = "https://mere.computer/ns/";

fn prefixes(text: &str) -> String {
    let mut rows = Vec::new();
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == "[prefixes]";
            continue;
        }
        if !inside || line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (name, value) = line
            .split_once('=')
            .unwrap_or_else(|| panic!("{CORE}: a prefix line {line:?} is not name = value"));
        let value = value.trim();
        let value = value
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .unwrap_or_else(|| panic!("{CORE}: prefix {name} is not a plain string"));
        rows.push(format!("    (\"{}\", \"{value}\"),", name.trim()));
    }
    assert!(!rows.is_empty(), "{CORE} declares no prefixes");
    format!(
        "pub const PREFIXES: [(&str, &str); {}] = [\n{}\n];\n",
        rows.len(),
        rows.join("\n")
    )
}

fn main() {
    println!("cargo:rerun-if-changed={CORE}");
    println!("cargo:rerun-if-changed={ALIGNMENT}");
    println!("cargo:rerun-if-changed={RDFS}");
    let text = std::fs::read_to_string(CORE).expect("the core pack is readable");
    let (header, canonical) = eidetic::pack::compile_authored(&text)
        .unwrap_or_else(|e| panic!("{CORE} does not compile: {e}"));
    let terms = header
        .vocabulary()
        .expect("the core pack's vocabulary body reads")
        .expect("the core pack declares a vocabulary")
        .terms;
    let mut ids = String::new();
    let mut table = String::new();
    for (i, term) in terms.iter().enumerate() {
        let local = term
            .iri
            .strip_prefix(NS)
            .unwrap_or_else(|| panic!("core term {} is outside {NS}", term.iri));
        let name: String = local
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_uppercase()
                } else {
                    '_'
                }
            })
            .collect();
        writeln!(ids, "pub const {name}: TermId = TermId({i});").unwrap();
        writeln!(table, "    (\"{}\", {name}),", term.iri).unwrap();
    }
    writeln!(
        ids,
        "\npub const TERMS: [(&str, TermId); {}] = [\n{table}];",
        terms.len()
    )
    .unwrap();
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    std::fs::write(out.join("core_pack.cbor"), canonical).expect("OUT_DIR is writable");
    std::fs::write(out.join("core_ids.rs"), ids).expect("OUT_DIR is writable");
    std::fs::write(out.join("core_prefixes.rs"), prefixes(&text)).expect("OUT_DIR is writable");
    let text = std::fs::read_to_string(ALIGNMENT).expect("the alignment pack is readable");
    let (_, alignment) = eidetic::pack::compile_authored(&text)
        .unwrap_or_else(|e| panic!("{ALIGNMENT} does not compile: {e}"));
    std::fs::write(out.join("alignment_pack.cbor"), alignment).expect("OUT_DIR is writable");
    std::fs::write(out.join("rdfs_pack.cbor"), rdfs_pack()).expect("OUT_DIR is writable");
}

fn rdfs_pack() -> Vec<u8> {
    use eidetic::pack::{BodyValue, PACK2_FORMAT, PackHeader, PackKind};
    use rdfs_identity::{RDFS_PACK_ID, RDFS_RULE_SET};

    const RULE_DIGEST: &[u8] = &[
        30, 32, 194, 92, 36, 66, 81, 195, 189, 79, 8, 146, 164, 61, 155, 31, 97, 115, 54, 189, 53,
        24, 19, 90, 136, 17, 57, 21, 55, 201, 165, 230, 13, 122,
    ];
    let text = std::fs::read_to_string(RDFS)
        .expect("the RDFS rules are readable")
        .replace("\r\n", "\n");
    let fields = BodyValue::Map(
        [
            (
                "language".into(),
                BodyValue::Text("https://www.w3.org/TR/sparql12-rl/".into()),
            ),
            (
                "revision".into(),
                BodyValue::Text("https://www.w3.org/TR/2026/WD-sparql12-rl-20261126/".into()),
            ),
            ("text".into(), BodyValue::Text(text)),
            ("digest".into(), BodyValue::Bytes(RULE_DIGEST.to_vec())),
        ]
        .into(),
    );
    PackHeader {
        format: PACK2_FORMAT.into(),
        id: RDFS_PACK_ID.into(),
        version: "0.1.0".into(),
        kind: vec![PackKind::Rules],
        licence: "MPL-2.0".into(),
        credit: vec!["Mark Alan Boykin".into(), "W3C RDF 1.1 Semantics".into()],
        requires: Vec::new(),
        provides: vec![format!("{RDFS_PACK_ID}#")],
        contributes: Vec::new(),
        scopes: Default::default(),
        parts: Vec::new(),
        body: [(
            PackKind::Rules,
            BodyValue::Map([(RDFS_RULE_SET.into(), fields)].into()),
        )]
        .into(),
    }
    .to_canonical()
    .expect("the embedded RDFS pack is canonical")
}
