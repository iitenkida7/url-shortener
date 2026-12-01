//! 🎯 クイズ：「〇〇検定」を 3〜5 問。答えると点数カードと高得点ランキングが出る。

use serde_json::{Value, json};

use crate::rooms::{Ctx, EntryCtx, Input, NewEntry, Placed, Plugin};
use crate::support::rooms::{MAX_NAME_CHARS, check_text, contains_url};

pub struct Quiz;

pub const MAX_QUESTIONS: usize = 5;
pub const MIN_QUESTIONS: usize = 3;

impl Plugin for Quiz {
    fn id(&self) -> &'static str {
        "quiz"
    }
    fn icon(&self) -> &'static str {
        "🎯"
    }
    fn name(&self) -> &'static str {
        "Quiz"
    }
    fn tagline(&self) -> &'static str {
        "“How well do you know me?” 3–5 questions with a score card."
    }
    fn action(&self) -> &'static str {
        "Make a quiz about me"
    }

    fn place(&self, input: &Input, _ctx: &Ctx) -> Result<Placed, &'static str> {
        let title = check_text(input.text("quiz_title").as_deref(), 40, true)?;
        let mut questions = Vec::new();
        for i in 0..MAX_QUESTIONS {
            let Some(text) = check_text(input.text(&format!("q{i}")).as_deref(), 60, false)? else {
                continue;
            };
            let choices = input.list(&format!("q{i}_choices"));
            if choices.len() < 2 {
                return Err("Each question needs at least 2 choices.");
            }
            if choices
                .iter()
                .any(|c| c.chars().count() > 30 || contains_url(c))
            {
                return Err("Each choice can be up to 30 characters.");
            }
            let answer = input.number(&format!("q{i}_answer")).unwrap_or(0);
            if !(0..choices.len() as i64).contains(&answer) {
                return Err("Pick the right answer for each question.");
            }
            questions.push(json!({ "text": text, "choices": choices.into_iter().take(4).collect::<Vec<_>>(), "answer": answer }));
        }
        if questions.len() < MIN_QUESTIONS {
            return Err("Add at least 3 questions.");
        }
        Ok(Placed::data(
            json!({ "title": title, "questions": questions }),
        ))
    }

    fn accepts_entries(&self) -> bool {
        true
    }

    fn entry(
        &self,
        data: &Value,
        input: &Input,
        _ctx: &EntryCtx,
    ) -> Result<NewEntry, &'static str> {
        let questions = data["questions"].as_array().cloned().unwrap_or_default();
        let mut correct = 0;
        let mut answers = Vec::new();
        for (i, q) in questions.iter().enumerate() {
            let Some(answer) = input.number(&format!("a{i}")) else {
                return Err("Answer every question.");
            };
            answers.push(answer.to_string());
            if Some(answer) == q["answer"].as_i64() {
                correct += 1;
            }
        }
        let score = if questions.is_empty() {
            0
        } else {
            correct * 100 / questions.len() as i64
        };
        let name = check_text(input.text("entry_name").as_deref(), MAX_NAME_CHARS, false)?;
        Ok(NewEntry {
            name,
            body: Some(answers.join(",")),
            value: Some(score),
            ..NewEntry::default()
        })
    }
}
