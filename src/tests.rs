use super::*;

fn assert_wrong_phase<T: fmt::Debug>(result: Result<T, StudyError>, phase: Phase) {
    assert!(
        matches!(
            result,
            Err(StudyError::WrongPhase { actual, .. }) if actual == phase
        ),
        "expected WrongPhase for {phase:?}, got {result:?}"
    );
}

#[test]
fn workflow_enforces_phase_order_and_edit_boundaries() {
    let mut target = StudyTarget::new("A topic").unwrap();
    let id = target.add_question("What is it?").unwrap();

    assert_eq!(target.phase(), Phase::Survey);
    assert_wrong_phase(target.start_recite(), Phase::Survey);
    assert_wrong_phase(target.set_entry(id, vec![]), Phase::Survey);
    assert_wrong_phase(target.end_recite(), Phase::Survey);

    target.begin_reading().unwrap();
    assert_eq!(target.phase(), Phase::Reading);
    assert_wrong_phase(target.add_question("Too late?"), Phase::Reading);
    assert_wrong_phase(target.set_recall(id, "Too early"), Phase::Reading);
    target.set_entry(id, vec![bullet("Entry answer")]).unwrap();

    target.start_recite().unwrap();
    assert_eq!(target.phase(), Phase::Reciting);
    assert_wrong_phase(target.start_recite(), Phase::Reciting);
    assert_eq!(target.sessions().len(), 1);
    assert_wrong_phase(target.set_entry(id, vec![]), Phase::Reciting);
    assert_wrong_phase(target.set_review(id, Review::default()), Phase::Reciting);
    target.set_recall(id, "Recall answer").unwrap();

    target.end_recite().unwrap();
    assert_eq!(target.phase(), Phase::Reviewing);
    assert_wrong_phase(target.set_recall(id, "Too late"), Phase::Reviewing);
    assert_wrong_phase(target.begin_reading(), Phase::Reviewing);
    target.set_review(id, Review::default()).unwrap();
    assert_eq!(
        target.sessions()[0].answer(id).unwrap().recall,
        "Recall answer"
    );
    assert_eq!(
        target.question(id).unwrap().entry,
        vec![bullet("Entry answer")]
    );
}

#[test]
fn questions_keep_ids_and_nested_bullets_keep_order() {
    let mut target = StudyTarget::new("# Topic").unwrap();
    let first = target.add_question("Duplicate prompt?").unwrap();
    let second = target.add_question("Duplicate prompt?").unwrap();
    assert_ne!(first, second);
    assert_eq!(target.questions()[0].id, first);
    assert_eq!(target.questions()[1].id, second);

    target.begin_reading().unwrap();
    let entries = vec![
        EntryBullet {
            text: "Second alphabetically".into(),
            children: vec![bullet("Z"), bullet("A")],
        },
        bullet("First alphabetically"),
    ];
    target.set_entry(first, entries.clone()).unwrap();
    target.start_recite().unwrap();
    target.end_recite().unwrap();
    assert_eq!(target.title(), "# Topic");
    assert_eq!(target.question(first).unwrap().entry, entries);
    assert!(target.question(second).unwrap().entry.is_empty());
    let order: Vec<_> = target.sessions()[0].answers().keys().copied().collect();
    assert_eq!(order, [first, second]);
}

#[test]
fn recite_sessions_and_per_question_reviews_stay_separate() {
    let mut target = StudyTarget::new("A topic").unwrap();
    let first = target.add_question("First?").unwrap();
    let second = target.add_question("Second?").unwrap();
    target.begin_reading().unwrap();
    target.start_recite().unwrap();
    target.set_recall(first, "First attempt").unwrap();
    target.end_recite().unwrap();
    let review = Review {
        rating: Some(Rating::try_from(2).unwrap()),
        notes: "Revisit the definition".into(),
    };
    target.set_review(first, review.clone()).unwrap();
    let earlier = target.sessions()[0].clone();
    assert_eq!(earlier.answer(first).unwrap().review, review);
    assert_eq!(earlier.answer(second), Some(&ReciteAnswer::default()));

    target.start_recite().unwrap();
    assert_eq!(target.sessions().len(), 2);
    let next = &target.sessions()[1];
    assert_eq!(next.answer(first), Some(&ReciteAnswer::default()));
    assert_eq!(next.answer(second), Some(&ReciteAnswer::default()));
    target.set_recall(first, "Second attempt").unwrap();
    target.end_recite().unwrap();
    let review = Review {
        rating: None,
        notes: "No rating yet".into(),
    };
    target.set_review(first, review.clone()).unwrap();
    assert_eq!(target.sessions()[0], earlier);
    assert_eq!(target.sessions()[1].answer(first).unwrap().review, review);
    assert_eq!(
        target.sessions()[1].answer(second),
        Some(&ReciteAnswer::default())
    );
}

#[test]
fn blank_title_and_prompt_and_empty_survey_are_rejected() {
    assert!(matches!(
        StudyTarget::new("\t"),
        Err(StudyError::EmptyTitle)
    ));
    let mut target = StudyTarget::new("A topic").unwrap();
    assert_eq!(target.add_question("\n"), Err(StudyError::EmptyQuestion));
    assert_eq!(target.begin_reading(), Err(StudyError::NoQuestions));
    assert_eq!(target.phase(), Phase::Survey);
    assert!(target.questions().is_empty());
}

#[test]
fn unknown_question_does_not_create_entries_or_answers() {
    let missing = QuestionId(1);
    let unknown = Err(StudyError::UnknownQuestion(missing));
    let mut target = StudyTarget::new("A topic").unwrap();
    target.add_question("A question?").unwrap();
    target.begin_reading().unwrap();
    assert_eq!(target.set_entry(missing, vec![bullet("No")]), unknown);
    target.start_recite().unwrap();
    assert_eq!(target.set_recall(missing, "No"), unknown);
    target.end_recite().unwrap();
    assert_eq!(target.set_review(missing, Review::default()), unknown);
    assert!(target.question(missing).is_none());
    assert!(target.sessions()[0].answer(missing).is_none());
}

#[test]
fn ratings_accept_only_one_through_five() {
    for value in 1..=5 {
        assert_eq!(Rating::try_from(value).unwrap().value(), value as u8);
    }
    for value in [i32::MIN, -1, 0, 6, 256, i32::MAX] {
        assert_eq!(Rating::try_from(value), Err(InvalidRating(value)));
    }
}

fn bullet(text: &str) -> EntryBullet {
    EntryBullet {
        text: text.into(),
        children: Vec::new(),
    }
}
