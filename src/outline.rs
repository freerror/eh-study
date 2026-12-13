//! Shared outline editing and the advisory word-overlap score.

use std::{borrow::Cow, collections::BTreeSet};

use crate::{EntryBullet, Phase, QuestionId, ReciteAnswer, StudyTarget};

pub enum BulletEdit<'a> {
    Insert(&'a str),
    Replace(&'a str),
    ToggleInsight,
    Delete,
}

/// Legacy free text is presented as one editable bullet without losing newlines.
pub fn recall_outline(answer: &ReciteAnswer) -> Cow<'_, [EntryBullet]> {
    if answer.recall.is_empty() {
        Cow::Borrowed(answer.recall_bullets())
    } else {
        Cow::Owned(vec![EntryBullet::new(&answer.recall, vec![])])
    }
}

/// A path gives sibling indices from the root. For insertion its last index
/// may also be immediately after the last sibling.
pub fn edit_bullet(
    target: &mut StudyTarget,
    location: (QuestionId, &[usize]),
    edit: BulletEdit<'_>,
) -> Result<(), String> {
    let (id, path) = location;
    let (index, parent) = path.split_last().ok_or("Select a bullet first.")?;
    let mut outline = match target.phase() {
        Phase::Reading => target
            .question(id)
            .ok_or("Question no longer exists.")?
            .entry
            .clone(),
        Phase::Reciting => current_recall(target, id)?,
        _ => return Err("Bullets are editable only in Reading or Reciting.".into()),
    };
    let siblings = parent
        .iter()
        .try_fold(&mut outline, |siblings, &index| {
            siblings.get_mut(index).map(|bullet| &mut bullet.children)
        })
        .ok_or("Bullet no longer exists.")?;
    apply(siblings, *index, edit)?;
    match target.phase() {
        Phase::Reciting => target.set_recall_outline(id, outline),
        _ => target.set_entry(id, outline),
    }
    .map_err(|err| err.to_string())
}

fn current_recall(target: &StudyTarget, id: QuestionId) -> Result<Vec<EntryBullet>, String> {
    let answer = target
        .sessions()
        .last()
        .and_then(|session| session.answer(id))
        .ok_or("Question is not in this session.")?;
    Ok(recall_outline(answer).into_owned())
}

fn apply(
    siblings: &mut Vec<EntryBullet>,
    index: usize,
    edit: BulletEdit<'_>,
) -> Result<(), &'static str> {
    match edit {
        BulletEdit::Insert(text) if index <= siblings.len() => {
            siblings.insert(index, EntryBullet::new(nonblank(text)?, vec![]));
        }
        BulletEdit::Delete if index < siblings.len() => {
            siblings.remove(index);
        }
        BulletEdit::ToggleInsight => {
            let bullet = siblings.get_mut(index).ok_or("Bullet no longer exists.")?;
            bullet.insight = !bullet.insight;
        }
        BulletEdit::Replace(text) => {
            siblings
                .get_mut(index)
                .ok_or("Bullet no longer exists.")?
                .text = nonblank(text)?.into();
        }
        _ => return Err("Bullet no longer exists."),
    }
    Ok(())
}

fn nonblank(text: &str) -> Result<&str, &'static str> {
    if text.trim().is_empty() {
        Err("Answer bullet must not be blank.")
    } else {
        Ok(text)
    }
}

/// Jaccard overlap of distinct lowercase words, including nested bullets.
/// Without words on both sides, there is no useful comparison.
pub fn similarity(entry: &[EntryBullet], recall: &str) -> Option<usize> {
    let mut expected = BTreeSet::new();
    collect_words(entry, &mut expected);
    score(&expected, &tokens(recall).collect())
}

/// Personal insights aren't recall attempts. Still compare their unmarked children.
pub fn outline_similarity(entry: &[EntryBullet], recall: &[EntryBullet]) -> Option<usize> {
    let (mut expected, mut recalled) = (BTreeSet::new(), BTreeSet::new());
    collect_words(entry, &mut expected);
    collect_words(recall, &mut recalled);
    score(&expected, &recalled)
}

fn score(expected: &BTreeSet<String>, recalled: &BTreeSet<String>) -> Option<usize> {
    if expected.is_empty() || recalled.is_empty() {
        return None;
    }
    Some(100 * expected.intersection(recalled).count() / expected.union(recalled).count())
}

fn collect_words(entry: &[EntryBullet], words: &mut BTreeSet<String>) {
    for bullet in entry {
        if !bullet.insight {
            words.extend(tokens(&bullet.text));
        }
        collect_words(&bullet.children, words);
    }
}

fn tokens(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(str::to_lowercase)
}
