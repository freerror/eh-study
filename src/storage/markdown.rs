//! A small, line-oriented Markdown format. Escape backslashes and line breaks
//! in headings and bullets; recall and notes use multiline blockquotes.

use std::{fmt::Write, io, iter::Peekable, str::Lines};

use crate::{EntryBullet, Phase, Question, QuestionId, Rating, ReciteSession, StudyTarget};

pub(super) fn encode_entry(target: &StudyTarget) -> String {
    let phase = if target.phase == Phase::Survey {
        "Survey"
    } else {
        "Reading"
    };
    let mut out = format!("# {}\n\nStudy phase: {phase}\n", escape(&target.title));
    for question in &target.questions {
        writeln!(out, "\n## {}\n", escape(&question.prompt)).unwrap();
        encode_bullets(&mut out, &question.entry, 0);
    }
    out
}

fn encode_bullets(out: &mut String, bullets: &[EntryBullet], indent: usize) {
    for bullet in bullets {
        writeln!(out, "{:indent$}- {}", "", escape(&bullet.text)).unwrap();
        encode_bullets(out, &bullet.children, indent + 2);
    }
}

pub(super) fn decode_entry(text: &str) -> io::Result<StudyTarget> {
    let mut lines = Document::new(text);
    let title = unescape(lines.field("# ")?)?;
    let mut target = StudyTarget::new(title).map_err(invalid)?;
    let reading = match lines.field("Study phase: ")? {
        "Reading" => true,
        "Survey" => false,
        _ => return Err(invalid("invalid entry phase")),
    };
    while lines.peek().is_some() {
        let prompt = unescape(lines.field("## ")?)?;
        let id = target.add_question(prompt).map_err(invalid)?;
        let entry = decode_bullets(&mut lines)?;
        if !reading && !entry.is_empty() {
            return Err(invalid("entry bullets in survey phase"));
        }
        target.questions[id.0].entry = entry;
    }
    if reading {
        target.begin_reading().map_err(invalid)?;
    }
    Ok(target)
}

fn decode_bullets(lines: &mut Document<'_>) -> io::Result<Vec<EntryBullet>> {
    let mut roots = Vec::new();
    let mut stack: Vec<EntryBullet> = Vec::new();
    while let Some(line) = lines.peek() {
        let trimmed = line.trim_start_matches(' ');
        let Some(text) = trimmed.strip_prefix("- ") else {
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
    for question in &target.questions {
        let answer = target.sessions[index].answer(question.id).unwrap();
        writeln!(out, "\n{}\n\nRecall:\n", question_heading(question)).unwrap();
        encode_quote(&mut out, &answer.recall);
        let rating = answer
            .review
            .rating
            .map_or("-".into(), |r| r.value().to_string());
        writeln!(out, "\nRating: {rating}\n\nReview notes:\n").unwrap();
        encode_quote(&mut out, &answer.review.notes);
    }
    out
}

fn question_heading(question: &Question) -> String {
    format!(
        "## Question {}: {}",
        question.id.0 + 1,
        escape(&question.prompt)
    )
}

pub(super) fn decode_session(
    text: &str,
    questions: &[Question],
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
    let mut session = ReciteSession::new(questions.iter().map(|q| q.id));
    for (index, question) in questions.iter().enumerate() {
        lines.expect(&question_heading(question))?;
        lines.expect("Recall:")?;
        let answer = session.answer_mut(QuestionId(index)).unwrap();
        answer.recall = lines.quote()?;
        answer.review.rating = decode_rating(lines.field("Rating: ")?)?;
        lines.expect("Review notes:")?;
        answer.review.notes = lines.quote()?;
    }
    if lines.peek().is_some() {
        return Err(invalid("unexpected content after recite answers"));
    }
    Ok((number, phase, session))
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
