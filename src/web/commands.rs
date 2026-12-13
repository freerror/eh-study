use eh_study::{
    Phase, QuestionId, Rating, Review, StudyTarget,
    outline::{BulletEdit, edit_bullet},
};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    Source {
        text: String,
    },
    Mode {
        phase: Phase,
    },
    Start,
    Finish,
    InsertQuestion {
        after: Option<usize>,
        text: String,
    },
    EditQuestion {
        index: usize,
        text: String,
    },
    DeleteQuestion {
        index: usize,
    },
    InsertBullet {
        index: usize,
        path: Vec<usize>,
        text: String,
    },
    EditBullet {
        index: usize,
        path: Vec<usize>,
        text: String,
    },
    DeleteBullet {
        index: usize,
        path: Vec<usize>,
    },
    ToggleInsight {
        index: usize,
        path: Vec<usize>,
    },
    Rate {
        index: usize,
        value: i32,
    },
    Notes {
        index: usize,
        text: String,
    },
}

impl Action {
    pub fn apply(self, target: &mut StudyTarget) -> Result<(), String> {
        match self {
            Self::Source { text } => {
                target.set_source(text);
                Ok(())
            }
            Self::Mode { phase } => model(target.switch_mode(phase)),
            Self::Start => model(target.start_recite()),
            Self::Finish => model(target.end_recite()),
            Self::InsertQuestion { after, text } => {
                let after = after.map(|index| id(target, index)).transpose()?;
                model(target.insert_question_after(after, text)).map(|_| ())
            }
            Self::EditQuestion { index, text } => {
                model(target.set_question_prompt(id(target, index)?, text))
            }
            Self::DeleteQuestion { index } => model(target.delete_question(id(target, index)?)),
            Self::InsertBullet { index, path, text } => {
                bullet(target, (index, &path), BulletEdit::Insert(&text))
            }
            Self::EditBullet { index, path, text } => {
                bullet(target, (index, &path), BulletEdit::Replace(&text))
            }
            Self::DeleteBullet { index, path } => {
                bullet(target, (index, &path), BulletEdit::Delete)
            }
            Self::ToggleInsight { index, path } => {
                bullet(target, (index, &path), BulletEdit::ToggleInsight)
            }
            Self::Rate { index, value } => update_review(target, index, |review| {
                review.rating = Some(model(Rating::try_from(value))?);
                Ok(())
            }),
            Self::Notes { index, text } => update_review(target, index, |review| {
                review.notes = text;
                Ok(())
            }),
        }
    }
}

fn model<T>(result: Result<T, impl std::fmt::Display>) -> Result<T, String> {
    result.map_err(|err| err.to_string())
}

fn id(target: &StudyTarget, index: usize) -> Result<QuestionId, String> {
    target
        .questions()
        .get(index)
        .map(|q| q.id)
        .ok_or_else(|| "Question no longer exists.".into())
}

fn bullet(
    target: &mut StudyTarget,
    (index, path): (usize, &[usize]),
    edit: BulletEdit<'_>,
) -> Result<(), String> {
    let question = id(target, index)?;
    edit_bullet(target, (question, path), edit)
}

fn update_review(
    target: &mut StudyTarget,
    index: usize,
    update: impl FnOnce(&mut Review) -> Result<(), String>,
) -> Result<(), String> {
    let question = id(target, index)?;
    let answer = target
        .sessions()
        .last()
        .and_then(|session| session.answer(question))
        .ok_or("Question is not in this session.")?;
    let mut review = answer.review.clone();
    update(&mut review)?;
    model(target.set_review(question, review))
}
