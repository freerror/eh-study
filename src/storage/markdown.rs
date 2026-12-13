//! A small, line-oriented Markdown format. Escape backslashes and line breaks
//! in headings and bullets; source notes, legacy recall and review notes use blockquotes.

use std::{collections::BTreeSet, fmt::Write, io, iter::Peekable, str::Lines};

use crate::{
    EntryBullet, Phase, Question, QuestionId, Rating, ReciteAnswer, ReciteSession, Review,
    StudyError, StudyTarget,
};

const PAUSED_READING: &str = "Active mode: Reading";
// A distinct Markdown list marker keeps legacy `- **Personal insight:** …` literal.
const INSIGHT: &str = "* **Personal insight:** ";

pub(super) fn encode_entry(target: &StudyTarget, paused: bool) -> String {
    let phase = if target.phase == Phase::Survey {
        "Survey"
    } else {
        "Reading"
    };
    let mut out = format!("# {}\n\nStudy phase: {phase}\n", escape(&target.title));
    if paused {
        writeln!(out, "\n{PAUSED_READING}").unwrap();
    }
    if !target.source.is_empty() {
        writeln!(out, "\nSource notes:\n").unwrap();
        encode_quote(&mut out, &target.source);
    }
    for id in &target.deleted_questions {
        writeln!(out, "\nDeleted question ID: {}", id.0 + 1).unwrap();
    }
    for (index, question) in target.questions.iter().enumerate() {
        writeln!(out, "\n## {}\n", escape(&question.prompt)).unwrap();
        if question.id.0 != index {
            writeln!(out, "Question ID: {}\n", question.id.0 + 1).unwrap();
        }
        encode_bullets(&mut out, &question.entry, 0);
    }
    out
}

fn encode_bullets(out: &mut String, bullets: &[EntryBullet], indent: usize) {
    for bullet in bullets {
        let marker = if bullet.insight { INSIGHT } else { "- " };
        writeln!(out, "{:indent$}{marker}{}", "", escape(&bullet.text)).unwrap();
        encode_bullets(out, &bullet.children, indent + 2);
    }
}

pub(super) fn decode_entry(text: &str) -> io::Result<(StudyTarget, bool)> {
    let mut lines = Document::new(text);
    let title = unescape(lines.field("# ")?)?;
    let mut target = StudyTarget::new(title).map_err(invalid)?;
    let reading = match lines.field("Study phase: ")? {
        "Reading" => true,
        "Survey" => false,
        _ => return Err(invalid("invalid entry phase")),
    };
    let paused = reading && lines.peek() == Some(PAUSED_READING);
    if paused {
        lines.expect(PAUSED_READING)?;
    }
    if lines.peek() == Some("Source notes:") {
        lines.expect("Source notes:")?;
        target.source = lines.quote()?;
    }
    while let Some(id) = lines.optional_field("Deleted question ID: ") {
        if !target.deleted_questions.insert(decode_question_id(id)?) {
            return Err(invalid("duplicate deleted question ID"));
        }
    }
    while lines.peek().is_some() {
        let question = decode_question(&mut lines, target.questions.len())?;
        target.questions.push(question);
    }
    let mut ids: Vec<_> = target
        .questions
        .iter()
        .map(|q| q.id.0)
        .chain(target.deleted_questions.iter().map(|id| id.0))
        .collect();
    ids.sort_unstable();
    if !ids
        .into_iter()
        .eq(0..target.questions.len() + target.deleted_questions.len())
    {
        return Err(invalid("invalid or duplicate question IDs"));
    }
    if reading {
        target.begin_reading().map_err(invalid)?;
    }
    Ok((target, paused))
}

fn decode_question(lines: &mut Document<'_>, index: usize) -> io::Result<Question> {
    let prompt = decode_prompt(lines.field("## ")?)?;
    let id = match lines.optional_field("Question ID: ") {
        Some(id) => decode_question_id(id)?,
        None => QuestionId(index),
    };
    let entry = decode_bullets(lines)?;
    if entry.iter().any(EntryBullet::has_insight) {
        return Err(invalid(StudyError::InsightInEntry));
    }
    Ok(Question { id, prompt, entry })
}

fn decode_prompt(text: &str) -> io::Result<String> {
    let prompt = unescape(text)?;
    if prompt.trim().is_empty() {
        return Err(invalid(StudyError::EmptyQuestion));
    }
    Ok(prompt)
}

fn decode_question_id(text: &str) -> io::Result<QuestionId> {
    text.parse::<usize>()
        .map_err(invalid)?
        .checked_sub(1)
        .map(QuestionId)
        .ok_or_else(|| invalid("question ID must be positive"))
}

fn decode_bullets(lines: &mut Document<'_>) -> io::Result<Vec<EntryBullet>> {
    let mut roots = Vec::new();
    let mut stack: Vec<EntryBullet> = Vec::new();
    while let Some(line) = lines.peek() {
        let trimmed = line.trim_start_matches(' ');
        let (text, insight) = if let Some(text) = trimmed.strip_prefix("- ") {
            (text, false)
        } else if let Some(text) = trimmed.strip_prefix(INSIGHT) {
            (text, true)
        } else {
            break;
        };
        let indent = line.len() - trimmed.len();
        if indent % 2 != 0 || indent / 2 > stack.len() {
            return Err(invalid("invalid bullet indentation"));
        }
        finish_bullets(&mut stack, &mut roots, indent / 2);
        stack.push(EntryBullet {
            text: unescape(text)?,
            children: Vec::new(),
            insight,
        });
        lines.0.next();
    }
    finish_bullets(&mut stack, &mut roots, 0);
    Ok(roots)
}

fn finish_bullets(stack: &mut Vec<EntryBullet>, roots: &mut Vec<EntryBullet>, depth: usize) {
    while stack.len() > depth {
        let bullet = stack.pop().unwrap();
        match stack.last_mut() {
            Some(parent) => parent.children.push(bullet),
            None => roots.push(bullet),
        }
    }
}

pub(super) fn session_phase(target: &StudyTarget, index: usize) -> Phase {
    if index + 1 == target.sessions.len() && target.phase == Phase::Reciting {
        Phase::Reciting
    } else {
        Phase::Reviewing
    }
}

pub(super) fn encode_session(target: &StudyTarget, index: usize) -> String {
    let phase = session_phase(target, index);
    let mut out = format!("# Recite session {}\n\nStudy phase: {phase:?}\n", index + 1);
    let session = &target.sessions[index];
    writeln!(out, "Questions: {}", session.answers().len()).unwrap();
    for question in &target.questions {
        let Some(answer) = session.answer(question.id) else {
            continue;
        };
        writeln!(
            out,
            "\n## Question {}: {}\n\nRecall:\n",
            question.id.0 + 1,
            escape(&question.prompt)
        )
        .unwrap();
        if answer.recall_bullets.is_empty() {
            encode_quote(&mut out, &answer.recall);
        } else {
            encode_bullets(&mut out, &answer.recall_bullets, 0);
        }
        let rating = answer
            .review
            .rating
            .map_or("-".into(), |r| r.value().to_string());
        writeln!(out, "\nRating: {rating}\n\nReview notes:\n").unwrap();
        encode_quote(&mut out, &answer.review.notes);
    }
    out
}

pub(super) fn decode_session(
    text: &str,
    target: &StudyTarget,
) -> io::Result<(usize, Phase, ReciteSession)> {
    let mut lines = Document::new(text);
    let number = lines
        .field("# Recite session ")?
        .parse::<usize>()
        .map_err(invalid)?;
    let phase = match lines.field("Study phase: ")? {
        "Reciting" => Phase::Reciting,
        "Reviewing" => Phase::Reviewing,
        _ => return Err(invalid("invalid recite phase")),
    };
    // Legacy files did not store the question count.
    let count = lines
        .optional_field("Questions: ")
        .map(str::parse::<usize>)
        .transpose()
        .map_err(invalid)?;
    let session = decode_session_answers(&mut lines, target, count)?;
    Ok((number, phase, session))
}

fn decode_session_answers(
    lines: &mut Document<'_>,
    target: &StudyTarget,
    count: Option<usize>,
) -> io::Result<ReciteSession> {
    let mut answers = Vec::new();
    let mut retired = BTreeSet::new();
    let mut remaining = target.questions.iter();
    while lines.peek().is_some() {
        let (number, prompt) = lines
            .field("## Question ")?
            .split_once(": ")
            .ok_or_else(|| invalid("invalid recite question heading"))?;
        let id = decode_question_id(number)?;
        // The heading's wording may predate a Survey edit; only the ID links the answer.
        decode_prompt(prompt)?;
        let answer = decode_answer(lines)?;
        if target.deleted_questions.contains(&id) {
            // A deletion hides historical answers without rewriting session files.
            if !retired.insert(id) {
                return Err(invalid("duplicate deleted question in recite session"));
            }
        } else if remaining.any(|question| question.id == id) {
            answers.push((id, answer));
        } else {
            return Err(invalid("unexpected or out-of-order recite question"));
        }
    }
    let actual = answers.len() + retired.len();
    if count.is_some_and(|count| count != actual)
        || (actual == 0 && (count.is_none() || target.deleted_questions.is_empty()))
    {
        return Err(invalid("invalid recite question count"));
    }
    Ok(ReciteSession::from_answers(answers))
}

fn decode_answer(lines: &mut Document<'_>) -> io::Result<ReciteAnswer> {
    lines.expect("Recall:")?;
    let recall_bullets = decode_bullets(lines)?;
    let recall = if recall_bullets.is_empty() {
        lines.quote()?
    } else {
        String::new()
    };
    let rating = decode_rating(lines.field("Rating: ")?)?;
    lines.expect("Review notes:")?;
    let notes = lines.quote()?;
    Ok(ReciteAnswer {
        recall,
        recall_bullets,
        review: Review { rating, notes },
    })
}

fn decode_rating(value: &str) -> io::Result<Option<Rating>> {
    if value == "-" {
        return Ok(None);
    }
    let value: i32 = value.parse().map_err(invalid)?;
    Rating::try_from(value).map(Some).map_err(invalid)
}

fn encode_quote(out: &mut String, text: &str) {
    for line in text.split('\n') {
        writeln!(out, "> {}", escape(line)).unwrap();
    }
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('\r', "\\r")
        .replace('\n', "\\n")
}

fn unescape(text: &str) -> io::Result<String> {
    let mut chars = text.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        out.push(if c == '\\' {
            match chars.next() {
                Some('\\') => '\\',
                Some('r') => '\r',
                Some('n') => '\n',
                _ => return Err(invalid("unknown Markdown storage escape")),
            }
        } else {
            c
        });
    }
    Ok(out)
}

struct Document<'a>(Peekable<Lines<'a>>);

impl<'a> Document<'a> {
    fn new(text: &'a str) -> Self {
        Self(text.lines().peekable())
    }

    fn peek(&mut self) -> Option<&'a str> {
        while self.0.peek() == Some(&"") {
            self.0.next();
        }
        self.0.peek().copied()
    }

    fn field(&mut self, prefix: &str) -> io::Result<&'a str> {
        let line = self.peek();
        self.0.next();
        line.and_then(|line| line.strip_prefix(prefix))
            .ok_or_else(|| invalid(format!("expected {prefix:?}, found {line:?}")))
    }

    fn optional_field(&mut self, prefix: &str) -> Option<&'a str> {
        let value = self.peek()?.strip_prefix(prefix)?;
        self.0.next();
        Some(value)
    }

    fn expect(&mut self, expected: &str) -> io::Result<()> {
        if self.peek() != Some(expected) {
            return Err(invalid(format!("expected {expected:?}")));
        }
        self.0.next();
        Ok(())
    }

    fn quote(&mut self) -> io::Result<String> {
        let mut out = unescape(self.field("> ")?)?;
        while let Some(line) = self.0.next_if(|line| line.starts_with("> ")) {
            out.push('\n');
            out.push_str(&unescape(&line[2..])?);
        }
        Ok(out)
    }
}

pub(super) fn invalid(message: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_string())
}
