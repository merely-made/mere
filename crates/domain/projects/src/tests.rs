use super::*;
use catchment::{MereBlobRef, MereId};
use mere_test_surface::Surface;

const ASSERTER: &str = "urn:test:asserter";
const PROJECT: Uuid = Uuid::from_u128(7);
const DRAFT: Uuid = Uuid::from_u128(8);

fn path(text: &str) -> RelPath {
    RelPath::new(text).unwrap()
}

fn oid(seed: u8) -> String {
    format!("{seed:02x}").repeat(20)
}

fn file(seed: u8) -> Content {
    Content::File(version(seed))
}

fn version(seed: u8) -> FileVersion {
    FileVersion {
        mode: Mode::Regular,
        blob: oid(seed),
        body: MereBlobRef {
            mere: MereId(Uuid::from_u128(1)),
            origin_device: [1; 32],
            content: [seed; 32],
            bytes: 3,
            transport: [seed; 32],
            sealed_bytes: 40,
        },
    }
}

fn repository() -> Repository {
    Repository {
        format: ObjectFormat::Sha1,
        roots: BTreeSet::from([oid(1)]),
    }
}

fn reference() -> ProjectReference {
    let members = Members::Listed(BTreeSet::from([path("src"), path("Cargo.toml")]));
    ProjectReference {
        project: PROJECT,
        name: "Notes".into(),
        repository: Some(repository()),
        scope: Scope::new(Some(path("apps/notes")), members),
        dependencies: BTreeMap::new(),
        forked_from: None,
        follows: BTreeSet::new(),
    }
}

fn change(base: Content, disk: Content) -> Change {
    Change {
        staged: base.clone(),
        base,
        disk,
        buffers: BTreeMap::new(),
        moved_from: None,
    }
}

fn draft(reference: Revision) -> PrivateDraft {
    PrivateDraft {
        draft: DRAFT,
        project: PROJECT,
        reference,
        base: Some(GitBase {
            repository: repository(),
            commit: oid(2),
            subtree: Some(oid(3)),
        }),
        follows: BTreeSet::new(),
        captured_at_ms: 5,
        device: "laptop".into(),
        changes: BTreeMap::from([(path("src/main.rs"), change(file(4), file(5)))]),
        unread: BTreeMap::new(),
    }
}

#[test]
fn the_pack_declares_every_term() {
    let (header, _) = eidetic::pack::compile_authored(vocab::PACK).unwrap();
    let declared: BTreeSet<String> = header
        .vocabulary()
        .unwrap()
        .unwrap()
        .terms
        .iter()
        .map(|term| term.iri.clone())
        .collect();
    assert_eq!(declared, vocab::TERMS.map(str::to_owned).into());
}

#[test]
fn concurrent_revisions_stay_heads_until_one_follows_both() {
    let mut graph = Surface::default();
    let reference = save_reference(&mut graph, ASSERTER, &reference()).unwrap();
    let first = save_draft(&mut graph, ASSERTER, &draft(reference)).unwrap();
    let revise = |seed: u8, follows: &[Revision]| {
        let mut next = draft(reference);
        next.changes = BTreeMap::from([(path("src/main.rs"), change(file(4), file(seed)))]);
        next.follows = follows.iter().copied().collect();
        next
    };
    let left = save_draft(&mut graph, ASSERTER, &revise(6, &[first])).unwrap();
    let right = save_draft(&mut graph, ASSERTER, &revise(7, &[first])).unwrap();
    let heads = |graph: &Surface| read(graph).unwrap().draft_heads(PROJECT)[&DRAFT].clone();
    assert_eq!(heads(&graph), BTreeSet::from([left, right]));
    let joined = save_draft(&mut graph, ASSERTER, &revise(8, &[left, right])).unwrap();
    assert_eq!(heads(&graph), BTreeSet::from([joined]));
    assert_eq!(read(&graph).unwrap().drafts.len(), 4);
}

#[test]
fn a_draft_stays_inside_the_scope_it_was_captured_under() {
    let mut graph = Surface::default();
    let narrow = save_reference(&mut graph, ASSERTER, &reference()).unwrap();
    let mut outside = draft(narrow);
    outside.changes = BTreeMap::from([(path("docs/plan.md"), change(file(4), file(5)))]);
    let refusal = save_draft(&mut graph, ASSERTER, &outside).unwrap_err();
    assert!(
        refusal.contains("outside the project's declared scope"),
        "{refusal}"
    );

    let mut wider = reference();
    wider.scope.members = Members::WholeRoot;
    wider.follows = BTreeSet::from([narrow]);
    let wide = save_reference(&mut graph, ASSERTER, &wider).unwrap();
    assert_eq!(
        read(&graph).unwrap().reference_heads(PROJECT),
        BTreeSet::from([wide])
    );
    outside.reference = wide;
    save_draft(&mut graph, ASSERTER, &outside).unwrap();
}

#[test]
fn drafts_refuse_other_projects_repositories_and_missing_ancestors() {
    let mut graph = Surface::default();
    let held = save_reference(&mut graph, ASSERTER, &reference()).unwrap();
    let mut neighbour = reference();
    neighbour.project = Uuid::from_u128(70);
    save_reference(&mut graph, ASSERTER, &neighbour).unwrap();

    let mut foreign = draft(held);
    foreign.project = neighbour.project;
    assert!(
        save_draft(&mut graph, ASSERTER, &foreign)
            .unwrap_err()
            .contains("another project")
    );

    let mut elsewhere = draft(held);
    elsewhere.base.as_mut().unwrap().repository.roots = BTreeSet::from([oid(9)]);
    assert!(
        save_draft(&mut graph, ASSERTER, &elsewhere)
            .unwrap_err()
            .contains("another repository")
    );

    let mut orphan = draft(held);
    orphan.follows = BTreeSet::from([Revision([9; 32])]);
    assert!(
        save_draft(&mut graph, ASSERTER, &orphan)
            .unwrap_err()
            .contains("absent")
    );

    let absent = draft(Revision([9; 32]));
    assert!(
        save_draft(&mut graph, ASSERTER, &absent)
            .unwrap_err()
            .contains("absent")
    );
    assert!(read(&graph).unwrap().drafts.is_empty());
}

#[test]
fn a_change_must_change_something_and_a_move_has_two_sides() {
    let mut graph = Surface::default();
    let held = save_reference(&mut graph, ASSERTER, &reference()).unwrap();
    let mut idle = draft(held);
    idle.changes = BTreeMap::from([(path("src/main.rs"), change(file(4), file(4)))]);
    assert!(
        save_draft(&mut graph, ASSERTER, &idle)
            .unwrap_err()
            .contains("nothing here differs")
    );

    let mut moved = draft(held);
    let mut arrival = change(Content::Absent, file(4));
    arrival.moved_from = Some(path("src/old.rs"));
    moved.changes = BTreeMap::from([(path("src/new.rs"), arrival)]);
    assert!(
        save_draft(&mut graph, ASSERTER, &moved)
            .unwrap_err()
            .contains("both of its sides")
    );
    moved
        .changes
        .insert(path("src/old.rs"), change(file(4), Content::Absent));
    save_draft(&mut graph, ASSERTER, &moved).unwrap();

    let mut unbased = draft(held);
    unbased.draft = Uuid::from_u128(80);
    unbased.base = None;
    assert!(
        save_draft(&mut graph, ASSERTER, &unbased)
            .unwrap_err()
            .contains("no base")
    );
    unbased.changes = BTreeMap::from([(path("src/main.rs"), change(Content::Absent, file(5)))]);
    save_draft(&mut graph, ASSERTER, &unbased).unwrap();
}

#[test]
fn a_forged_record_or_link_is_refused() {
    let mut graph = Surface::default();
    let held = save_reference(&mut graph, ASSERTER, &reference()).unwrap();
    let revision = save_draft(&mut graph, ASSERTER, &draft(held)).unwrap();
    let from = address::<PrivateDraft>(revision);
    let to = address::<ProjectReference>(held);
    let mut linked = graph.clone();
    put_statement(&mut linked, ASSERTER, &from, &to, "forged", vocab::FOLLOWS).unwrap();
    assert!(validate(&linked).unwrap_err().contains("links differ"));

    let iri = address::<ProjectReference>(Revision([5; 32]));
    let body = reference().canonical().unwrap();
    let forged = record_of(&iri, vocab::PROJECT_REFERENCE, &[property(&iri, body)]).unwrap();
    put_record(&mut graph, forged).unwrap();
    assert!(
        validate(&graph)
            .unwrap_err()
            .contains("differs from its address")
    );
}

#[test]
fn unsaved_text_supersedes_the_disk_it_was_opened_on() {
    let mut edited = change(file(4), file(5));
    let buffer = |opened| Buffer {
        opened,
        text: version(6),
    };
    edited.buffers = BTreeMap::from([("knot".into(), buffer(file(5)))]);
    assert_eq!(edited.working_versions(), [Version::Buffer("knot".into())]);
    edited.buffers = BTreeMap::from([("knot".into(), buffer(file(4)))]);
    assert_eq!(
        edited.working_versions(),
        [Version::Disk, Version::Buffer("knot".into())]
    );
}

#[test]
fn paths_and_private_names_are_checked() {
    for bad in [
        "",
        "/a",
        "a//b",
        "../a",
        "a/./b",
        "a\\b",
        "C:/a",
        ".git/config",
        "a/.GIT",
        "GIT~1/x",
        "nul",
        "com1.txt",
        "a.",
        "a\nb",
    ] {
        assert!(RelPath::new(bad).is_err(), "{bad:?}");
    }
    assert!(!path("srcs/a").within(&path("src")));
    let mut scope = Scope::new(None, Members::WholeRoot);
    scope.exclude.insert(path("dist"));
    assert_eq!(scope.membership(&path("dist/app.js")), Membership::Outside);
    assert_eq!(
        scope.membership(&path("web/.env.local")),
        Membership::Private
    );
    assert_eq!(
        scope.membership(&path("web/environment.ts")),
        Membership::Member
    );
    scope.members = Members::Listed(BTreeSet::from([path("web/.env.example")]));
    assert_eq!(
        scope.membership(&path("web/.env.example")),
        Membership::Member
    );
}
