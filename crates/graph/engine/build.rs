use std::fmt::Write as _;
use std::path::PathBuf;

#[path = "src/profile/owl2rl/identity.rs"]
mod owl2rl_identity;
#[path = "src/profile/rdfs/identity.rs"]
mod rdfs_identity;

const CORE: &str = "src/profile/core/pack.toml";
const ALIGNMENT: &str = "src/profile/alignment/pack.toml";
const RDFS_01: &str = "src/profile/rdfs/rules-0.1.0.srl";
const RDFS: &str = "src/profile/rdfs/rules.srl";
const OWL2_RL: &str = "src/profile/owl2rl/rules.srl";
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
    #[cfg(feature = "bundled-contexts")]
    check_contexts();
    println!("cargo:rerun-if-changed={CORE}");
    println!("cargo:rerun-if-changed={ALIGNMENT}");
    println!("cargo:rerun-if-changed={RDFS_01}");
    println!("cargo:rerun-if-changed={RDFS}");
    println!("cargo:rerun-if-changed={OWL2_RL}");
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
    let rdfs = rules_pack(&RulesPack {
        path: RDFS_01,
        version: "0.1.0",
        id: rdfs_identity::RDFS_PACK_ID,
        set: rdfs_identity::RDFS_RULE_SET,
        credit: "W3C RDF 1.1 Semantics",
        digest: "1e20c25c244251c3bd4f0892a43d9b1f617336bd3518135a8811391537c9a5e60d7a",
    });
    std::fs::write(out.join("rdfs_01_pack.cbor"), rdfs).expect("OUT_DIR is writable");
    let rdfs = rules_pack(&RulesPack {
        path: RDFS,
        version: "0.2.0",
        id: rdfs_identity::RDFS_PACK_ID,
        set: rdfs_identity::RDFS_RULE_SET,
        credit: "W3C RDF 1.2 Semantics",
        digest: "1e201735fe14797f422bb9a5faa5be07c753e605b98b45ebf408cc5c79acc9ca5fdc",
    });
    std::fs::write(out.join("rdfs_pack.cbor"), rdfs).expect("OUT_DIR is writable");
    let owl = rules_pack(&RulesPack {
        path: OWL2_RL,
        version: "0.1.0",
        id: owl2rl_identity::OWL2_RL_PACK_ID,
        set: owl2rl_identity::OWL2_RL_RULE_SET,
        credit: "W3C OWL 2 Web Ontology Language Profiles",
        digest: "1e20a9b2e806e2512f2eb0b3b6b2ada81c9a6d44855ab6d0f7895f432b9302ee8aa9",
    });
    std::fs::write(out.join("owl2_rl_pack.cbor"), owl).expect("OUT_DIR is writable");
}

struct RulesPack {
    version: &'static str,
    path: &'static str,
    id: &'static str,
    set: &'static str,
    credit: &'static str,
    digest: &'static str,
}

fn rules_pack(pack: &RulesPack) -> Vec<u8> {
    use eidetic::pack::{BodyValue, PACK2_FORMAT, PackHeader, PackKind};

    let text = std::fs::read_to_string(pack.path)
        .unwrap_or_else(|e| panic!("{} is unreadable: {e}", pack.path))
        .replace("\r\n", "\n");
    let digest = (0..pack.digest.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&pack.digest[at..at + 2], 16).expect("a hex digest"))
        .collect();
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
            ("digest".into(), BodyValue::Bytes(digest)),
        ]
        .into(),
    );
    PackHeader {
        format: PACK2_FORMAT.into(),
        id: pack.id.into(),
        version: pack.version.into(),
        kind: vec![PackKind::Rules],
        licence: "MPL-2.0".into(),
        credit: vec!["Mark Alan Boykin".into(), pack.credit.into()],
        requires: Vec::new(),
        provides: vec![format!("{}#", pack.id)],
        contributes: Vec::new(),
        scopes: Default::default(),
        parts: Vec::new(),
        body: [(
            PackKind::Rules,
            BodyValue::Map([(pack.set.into(), fields)].into()),
        )]
        .into(),
    }
    .to_canonical()
    .expect("the embedded rules pack is canonical")
}

#[cfg(feature = "bundled-contexts")]
fn check_contexts() {
    use sha2::{Digest, Sha256};

    // Data Integrity §2.4. Check the actual bytes, including line endings.
    for (path, expected) in [
        (
            "assets/data-integrity-v2.jsonld",
            "67f21e6e33a6c14e5ccfd2fc7865f7474fb71a04af7e94136cb399dfac8ae8f4",
        ),
        (
            "assets/multikey-v1.jsonld",
            "ba2c182de2d92f7e47184bcca8fcf0beaee6d3986c527bf664c195bbc7c58597",
        ),
        (
            "assets/jwk-v1.jsonld",
            "0f14b62f6071aafe00df265770ea0c7508e118247d79b7d861a406d2aa00bece",
        ),
    ] {
        println!("cargo:rerun-if-changed={path}");
        let bytes = std::fs::read(path).expect("bundled security context");
        let actual = Sha256::digest(bytes);
        let actual: String = actual.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(actual, expected, "{path}: Data Integrity context changed");
    }
}
