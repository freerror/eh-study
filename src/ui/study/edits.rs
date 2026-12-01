use eh_study::{EntryBullet, QuestionId, StudyTarget};

use crate::ui::outline::{Item, Location};

pub(in crate::ui) struct Edit {
    pub row: usize,
    action: Action,
}

enum Action {
    Question(Option<QuestionId>),
    Insert(Location),
    Replace(Location),
}

impl Edit {
    pub fn question(target: &StudyTarget, selected: usize) -> Self {
        let after = target.questions().get(selected).map(|question| question.id);
        let row = after.map_or(0, |_| selected + 1);
        Self {
            row,
            action: Action::Question(after),
        }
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
        !matches!(self.action, Action::Replace(_))
    }

    pub fn number_and_depth(&self) -> (usize, usize) {
        match &self.action {
            Action::Question(_) => (self.row + 1, 0),
            Action::Insert(location) | Action::Replace(location) => (0, location.path.len()),
        }
    }

    pub fn apply(&self, target: &mut StudyTarget, text: &str) -> Result<Location, String> {
        let location = match &self.action {
            Action::Question(after) => {
                let question = target
                    .insert_question_after(*after, text)
                    .map_err(|e| e.to_string())?;
                return Ok(Location {
                    question,
                    path: Vec::new(),
                });
            }
            Action::Insert(location) | Action::Replace(location) => location,
        };
        if text.trim().is_empty() {
            return Err("Answer bullet must not be blank.".into());
        }
        let mut entry = target
            .question(location.question)
            .ok_or("Question no longer exists.")?
            .entry
            .clone();
        let (index, parent) = location.path.split_last().ok_or("Select a bullet first.")?;
        let siblings = children_at(&mut entry, parent).ok_or("Bullet no longer exists.")?;
        if self.is_insert() {
            siblings.insert(
                *index,
                EntryBullet {
                    text: text.into(),
                    children: Vec::new(),
                },
            );
        } else {
            siblings
                .get_mut(*index)
                .ok_or("Bullet no longer exists.")?
                .text = text.into();
        }
        target
            .set_entry(location.question, entry)
            .map_err(|e| e.to_string())?;
        Ok(location.clone())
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
