use super::*;
use crate::QuestionId;

#[test]
fn insertion_preserves_legacy_session_answers_and_round_trips_each_mode() {
    let temp = tempfile::tempdir().unwrap();
    let store = MarkdownStore::new(temp.path());
    let mut target = reviewed_target();
    let first = target.questions()[0].id;
    let last = target.questions()[1].id;
    let mut stored = store.new_target(&target);
    stored.save(&target).unwrap();
    let first_path = &stored.sessions[0];
    // Simulate a pre-upgrade file with no question-count field.
    let legacy = fs::read_to_string(first_path)
        .unwrap()
        .replace("Questions: 2\n", "");
    fs::write(first_path, &legacy).unwrap();
    assert_eq!(store.open_target(basename(&stored)).unwrap().1, target);

    target.switch_mode(Phase::Survey).unwrap();
    let inserted = target
        .insert_question_after(Some(first), "Inserted")
        .unwrap();
    stored.save(&target).unwrap();
    assert_eq!(fs::read_to_string(&stored.sessions[0]).unwrap(), legacy);
    let (mut stored, mut loaded) = store.open_target(basename(&stored)).unwrap();
    assert_eq!(loaded, target);
    for mode in [
        Phase::Reading,
        Phase::Survey,
        Phase::Reciting,
        Phase::Reviewing,
    ] {
        loaded.switch_mode(mode).unwrap();
        if mode == Phase::Reading {
            loaded
                .set_entry(last, vec![bullet("Last entry", vec![])])
                .unwrap();
        }
        stored.save(&loaded).unwrap();
        assert_eq!(store.open_target(basename(&stored)).unwrap().1, loaded);
        assert_eq!(session_ids(&loaded), [first, last]);
    }
    assert!(loaded.sessions()[0].answer(inserted).is_none());
    assert_eq!(loaded.sessions()[0], target.sessions()[0]);

    let finished = fs::read(&stored.sessions[0]).unwrap();
    loaded.start_recite().unwrap();
    stored.save(&loaded).unwrap();
    assert_eq!(fs::read(&stored.sessions[0]).unwrap(), finished);
    assert_eq!(session_ids(&loaded), [first, inserted, last]);
    assert_eq!(store.open_target(basename(&stored)).unwrap().1, loaded);
}

#[test]
fn session_load_still_rejects_unknown_duplicate_and_out_of_order_question_ids() {
    let target = reviewed_target();
    let saved = encode_session(&target, 0);
    for (first, second) in [(1, 3), (1, 1), (2, 1)] {
        let changed = saved
            .replace(
                "## Question 1: Same prompt",
                &format!("## Question {first}: First"),
            )
            .replace(
                "## Question 2: Same prompt",
                &format!("## Question {second}: Second"),
            );
        let err = decode_session(&changed, &target).unwrap_err();
        assert!(
            err.to_string()
                .contains("unexpected or out-of-order recite question")
        );
    }
}

#[test]
fn deleting_one_question_keeps_surviving_answers_from_all_sessions() {
    let temp = tempfile::tempdir().unwrap();
    let store = MarkdownStore::new(temp.path());
    let mut target = reviewed_target();
    let removed = target.questions()[0].id;
    let kept = target.questions()[1].id;
    let old_answer = target.sessions()[0].answer(kept).unwrap().clone();
    target.start_recite().unwrap();
    target.set_recall(kept, "Second recall").unwrap();
    target.end_recite().unwrap();
    let mut stored = store.new_target(&target);
    stored.save(&target).unwrap();
    let legacy = fs::read_to_string(&stored.sessions[0])
        .unwrap()
        .replace("Questions: 2\n", "");
    fs::write(&stored.sessions[0], &legacy).unwrap();
    let latest = fs::read(&stored.sessions[1]).unwrap();

    target.switch_mode(Phase::Survey).unwrap();
    target.delete_question(removed).unwrap();
    target.switch_mode(Phase::Reviewing).unwrap();
    stored.save(&target).unwrap();
    let (_, reopened) = store.open_target(basename(&stored)).unwrap();
    assert_eq!(reopened, target);
    assert_eq!(session_ids(&reopened), [kept]);
    assert_eq!(reopened.sessions()[0].answer(kept), Some(&old_answer));
    assert_eq!(
        reopened.sessions()[1].answer(kept).unwrap().recall,
        "Second recall"
    );
    assert_eq!(fs::read_to_string(&stored.sessions[0]).unwrap(), legacy);
    assert_eq!(fs::read(&stored.sessions[1]).unwrap(), latest);
}

fn reviewed_target() -> StudyTarget {
    let mut target = StudyTarget::new("Topic").unwrap();
    target.add_question("Same prompt").unwrap();
    let last = target.add_question("Same prompt").unwrap();
    target.switch_mode(Phase::Reciting).unwrap();
    target.set_recall(last, "Last recall").unwrap();
    target.switch_mode(Phase::Reviewing).unwrap();
    target
        .set_review(
            last,
            Review {
                rating: Some(Rating::try_from(4).unwrap()),
                notes: "Last notes".into(),
            },
        )
        .unwrap();
    target
}

fn session_ids(target: &StudyTarget) -> Vec<QuestionId> {
    target
        .session_questions()
        .iter()
        .map(|question| question.id)
        .collect()
}
