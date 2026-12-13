use std::{
    borrow::Cow,
    hash::{DefaultHasher, Hash, Hasher},
};

use eh_study::{
    EntryBullet, Phase, Question, Rating, ReciteAnswer, StudyTarget,
    outline::{outline_similarity, recall_outline},
};
use serde::Serialize;

#[derive(Serialize)]
pub struct Snapshot<'a> {
    name: &'a str,
    title: &'a str,
    source: &'a str,
    phase: Phase,
    revision: String,
    session: usize,
    questions: Vec<QuestionView<'a>>,
}

#[derive(Serialize)]
struct QuestionView<'a> {
    index: usize,
    prompt: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    entry: Option<&'a [EntryBullet]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    recall: Option<Cow<'a, [EntryBullet]>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    review: Option<ReviewView<'a>>,
}

#[derive(Serialize)]
struct ReviewView<'a> {
    notes: &'a str,
    rating: Option<u8>,
    similarity: Option<usize>,
}

impl<'a> Snapshot<'a> {
    pub fn new(name: &'a str, target: &'a StudyTarget) -> Self {
        let phase = target.phase();
        let latest = target.sessions().last();
        let questions = target
            .questions()
            .iter()
            .enumerate()
            .filter_map(|(index, question)| {
                let answer = latest.and_then(|session| session.answer(question.id));
                question_view((index, question), phase, answer)
            })
            .collect();
        Self {
            name,
            title: target.title(),
            source: target.source(),
            phase,
            revision: revision(target),
            session: target.sessions().len(),
            questions,
        }
    }
}

fn question_view<'a>(
    (index, question): (usize, &'a Question),
    phase: Phase,
    answer: Option<&'a ReciteAnswer>,
) -> Option<QuestionView<'a>> {
    let mut view = QuestionView {
        index,
        prompt: &question.prompt,
        entry: None,
        recall: None,
        review: None,
    };
    match phase {
        Phase::Survey => {}
        Phase::Reading => view.entry = Some(&question.entry),
        Phase::Reciting => view.recall = Some(recall_outline(answer?)),
        Phase::Reviewing => {
            let answer = answer?;
            let recall = recall_outline(answer);
            view.review = Some(ReviewView {
                notes: &answer.review.notes,
                rating: answer.review.rating.map(Rating::value),
                similarity: outline_similarity(&question.entry, &recall),
            });
            view.entry = Some(&question.entry);
            view.recall = Some(recall);
        }
    }
    Some(view)
}

// Optimistic guard for stale views. This is not a cross-process write lock.
pub fn revision(target: &StudyTarget) -> String {
    let mut hash = DefaultHasher::new();
    target.hash(&mut hash);
    format!("{:016x}", hash.finish())
}
