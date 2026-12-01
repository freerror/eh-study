use eh_study::{EntryBullet, Phase, QuestionId, StudyTarget};

use crate::ui::outline::{Item, Location};

pub(in crate::ui) struct Edit {
    pub row: usize,
    action: Action,
}

enum Action {
    InsertQuestion(Option<QuestionId>),
    ReplaceQuestion(QuestionId),
    Insert(Location),
    Replace(Location),
}

impl Edit {
    pub fn insert_question(target: &StudyTarget, selected: usize) -> Self {
        let after = target.questions().get(selected).map(|question| question.id);
        let row = after.map_or(0, |_| selected + 1);
        Self {
            row,
            action: Action::InsertQuestion(after),
        }
    }

    pub fn replace_question(target: &StudyTarget, row: usize) -> Option<(Self, &str)> {
        let question = target.questions().get(row)?;
        Some((
            Self {
                row,
                action: Action::ReplaceQuestion(question.id),
            },
            &question.prompt,
        ))
    }

    pub fn bullet<'a>(
        outline: &[Item<'a>],
        selected: usize,
        command: char,
    ) -> Option<(Self, &'a str)> {
        let item = outline.get(selected)?;
        let mut location = item.location.clone();
        let mut row = selected + 1;
        match command {
            'a' if !location.path.is_empty() => {
                // A sibling follows the selected bullet's entire subtree.
                row += outline[row..]
                    .iter()
                    .take_while(|other| {
                        other.location.question == location.question
                            && other.location.path.starts_with(&location.path)
                    })
                    .count();
                *location.path.last_mut().unwrap() += 1;
            }
            'a' => location.path.push(0),
            'n' if !location.path.is_empty() => location.path.push(0),
            'e' if !location.path.is_empty() => {
                return Some((
                    Self {
                        row: selected,
                        action: Action::Replace(location),
                    },
                    item.text,
                ));
            }
            _ => return None,
        }
        Some((
            Self {
                row,
                action: Action::Insert(location),
            },
            "",
        ))
    }

    pub fn is_insert(&self) -> bool {
        matches!(self.action, Action::InsertQuestion(_) | Action::Insert(_))
    }

    pub fn number_and_depth(&self) -> (usize, usize) {
        match &self.action {
            Action::InsertQuestion(_) | Action::ReplaceQuestion(_) => (self.row + 1, 0),
            Action::Insert(location) | Action::Replace(location) => (0, location.path.len()),
        }
    }

    pub fn apply(&self, target: &mut StudyTarget, text: &str) -> Result<Location, String> {
        let question = match &self.action {
            Action::InsertQuestion(after) => target
                .insert_question_after(*after, text)
                .map_err(|e| e.to_string())?,
            Action::ReplaceQuestion(id) => {
                target
                    .set_question_prompt(*id, text)
                    .map_err(|e| e.to_string())?;
                *id
            }
            Action::Insert(location) | Action::Replace(location) => {
                return self.apply_bullet(target, location, text);
            }
        };
        Ok(Location {
            question,
            path: Vec::new(),
        })
    }

    fn apply_bullet(
        &self,
        target: &mut StudyTarget,
        location: &Location,
        text: &str,
    ) -> Result<Location, String> {
        if text.trim().is_empty() {
            return Err("Answer bullet must not be blank.".into());
        }
        update_bullet(target, location, |siblings, index| {
            if self.is_insert() {
                if index > siblings.len() {
                    return Err("Bullet no longer exists.");
                }
                siblings.insert(index, leaf(text));
            } else {
                siblings
                    .get_mut(index)
                    .ok_or("Bullet no longer exists.")?
                    .text = text.into();
            }
            Ok(())
        })?;
        Ok(location.clone())
    }
}

pub(super) fn delete(target: &mut StudyTarget, location: &Location) -> Result<(), String> {
    if target.phase() == Phase::Survey {
        return target
            .delete_question(location.question)
            .map_err(|e| e.to_string());
    }
    update_bullet(target, location, |siblings, index| {
        if index >= siblings.len() {
            return Err("Bullet no longer exists.");
        }
        siblings.remove(index);
        Ok(())
    })
}

fn update_bullet(
    target: &mut StudyTarget,
    location: &Location,
    update: impl FnOnce(&mut Vec<EntryBullet>, usize) -> Result<(), &'static str>,
) -> Result<(), String> {
    let (index, parent) = location.path.split_last().ok_or("Select a bullet first.")?;
    let reciting = target.phase() == Phase::Reciting;
    let mut outline = if reciting {
        recall_outline(target, location.question)?
    } else {
        target
            .question(location.question)
            .ok_or("Question no longer exists.")?
            .entry
            .clone()
    };
    let siblings = children_at(&mut outline, parent).ok_or("Bullet no longer exists.")?;
    update(siblings, *index)?;
    if reciting {
        target.set_recall_outline(location.question, outline)
    } else {
        target.set_entry(location.question, outline)
    }
    .map_err(|e| e.to_string())
}

fn recall_outline(target: &StudyTarget, id: QuestionId) -> Result<Vec<EntryBullet>, String> {
    let answer = target
        .sessions()
        .last()
        .and_then(|session| session.answer(id))
        .ok_or("Question is not in this session.")?;
    Ok(if answer.recall.is_empty() {
        answer.recall_bullets().to_vec()
    } else {
        vec![leaf(&answer.recall)]
    })
}

fn leaf(text: &str) -> EntryBullet {
    EntryBullet {
        text: text.into(),
        children: Vec::new(),
    }
}

fn children_at<'a>(
    mut entry: &'a mut Vec<EntryBullet>,
    path: &[usize],
) -> Option<&'a mut Vec<EntryBullet>> {
    for &index in path {
        entry = &mut entry.get_mut(index)?.children;
    }
    Some(entry)
}
