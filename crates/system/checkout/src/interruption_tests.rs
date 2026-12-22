use super::*;
use crate::recover::Point;

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in from.read_dir().unwrap() {
        let entry = entry.unwrap();
        let next = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &next);
        } else {
            fs::copy(entry.path(), next).unwrap();
        }
    }
}

fn interrupted_at_every_write(point: Point) {
    let desk = desk();
    let project = project(&desk);
    edits(&desk.laptop);
    let mut shelf = Shelf::default();
    let draft = capture(&desk.laptop, &project, vec![], &mut shelf).draft;
    let review = Checkout::open(&desk.phone)
        .unwrap()
        .review(&project, &draft, &NONE, &mut shelf)
        .unwrap();
    for at in 0..review.steps.len() {
        let target = desk.state.join(format!("phone-{at}"));
        copy(&desk.phone, &target);
        let phone = Checkout::open(&target).unwrap();
        let state = desk.state.join("recoveries");
        let recovery = phone
            .prepare(
                &project,
                &draft,
                &review,
                everything(&review),
                &state,
                &mut shelf,
            )
            .unwrap();
        let writes: Vec<String> = recovery.paths().map(str::to_owned).collect();
        let stopped = recovery
            .run_until(&phone, &mut |p, n| (p, n) != (point, at))
            .unwrap_err();
        assert!(stopped.contains("interrupted"), "{stopped}");
        let second = phone.prepare(
            &project,
            &draft,
            &review,
            everything(&review),
            &state,
            &mut shelf,
        );
        assert!(second.unwrap_err().contains("unfinished"));

        let applied = matches!(point, Point::Replaced | Point::Marked);
        let own = &writes[at];
        if applied {
            put(&target, own, "my later edit\n");
        }
        let [reopened] = &Recovery::unfinished(&state, &phone).unwrap()[..] else {
            panic!()
        };
        let outcome = reopened.run(&phone).unwrap();
        assert_eq!(outcome.completed, writes, "{point:?} {at}");
        for file in &writes {
            let expected = if applied && file == own {
                Some(b"my later edit\n".to_vec())
            } else {
                get(&desk.laptop, file)
            };
            assert_eq!(get(&target, file), expected, "{file} after {point:?} {at}");
        }
        assert!(Recovery::unfinished(&state, &phone).unwrap().is_empty());
        let left = git(&target, &["status", "--porcelain", "-uall"]);
        assert!(!left.contains(".mere-recovery-"), "{left}");
    }
}

#[test]
fn recovery_resumes_after_stopping_before_its_intent_is_recorded() {
    interrupted_at_every_write(Point::Prepared);
}

#[test]
fn recovery_resumes_after_stopping_before_a_file_is_replaced() {
    interrupted_at_every_write(Point::Intended);
}

#[test]
fn a_replaced_file_is_not_written_twice() {
    interrupted_at_every_write(Point::Replaced);
}

#[test]
fn a_finished_file_is_not_written_twice() {
    interrupted_at_every_write(Point::Marked);
}

#[test]
fn an_edit_during_an_interruption_is_left_alone_and_reported() {
    let desk = desk();
    let project = project(&desk);
    edits(&desk.laptop);
    let mut shelf = Shelf::default();
    let draft = capture(&desk.laptop, &project, vec![], &mut shelf).draft;
    let phone = Checkout::open(&desk.phone).unwrap();
    let review = phone.review(&project, &draft, &NONE, &mut shelf).unwrap();
    let recovery = phone
        .prepare(
            &project,
            &draft,
            &review,
            everything(&review),
            &desk.state,
            &mut shelf,
        )
        .unwrap();
    recovery
        .run_until(&phone, &mut |p, n| (p, n) != (Point::Intended, 1))
        .unwrap_err();
    let next: String = recovery.paths().nth(1).unwrap().to_owned();
    put(&desk.phone, &next, "written meanwhile\n");
    let outcome = recovery.run(&phone).unwrap();
    assert_eq!(outcome.changed_since, std::slice::from_ref(&next));
    assert_eq!(outcome.completed.len(), 5);
    assert_eq!(get(&desk.phone, &next).unwrap(), b"written meanwhile\n");
    assert_eq!(Recovery::unfinished(&desk.state, &phone).unwrap().len(), 1);
    recovery.leave_the_rest().unwrap();
    assert!(
        Recovery::unfinished(&desk.state, &phone)
            .unwrap()
            .is_empty()
    );
}
