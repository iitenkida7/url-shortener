//! 🗳 投票：2〜4 択。1 人 1 票、投票した人（と持ち主）だけ結果が見える。

use serde_json::{Value, json};

use crate::rooms::{Ctx, EntryCtx, Input, NewEntry, Placed, Plugin};
use crate::support::rooms::{MAX_TITLE_CHARS, check_text, contains_url};

pub struct Poll;

pub const MAX_CHOICE_CHARS: usize = 30;

impl Plugin for Poll {
    fn id(&self) -> &'static str {
        "poll"
    }
    fn icon(&self) -> &'static str {
        "🗳"
    }
    fn name(&self) -> &'static str {
        "Poll"
    }
    fn tagline(&self) -> &'static str {
        "Ask a question with 2–4 choices. One vote each."
    }
    fn action(&self) -> &'static str {
        "Ask everyone"
    }

    fn place(&self, input: &Input, _ctx: &Ctx) -> Result<Placed, &'static str> {
        let question = check_text(input.text("question").as_deref(), MAX_TITLE_CHARS, true)?;
        let mut choices = Vec::new();
        for choice in input.list("choices") {
            if choice.chars().count() > MAX_CHOICE_CHARS {
                return Err("Each choice can be up to 30 characters.");
            }
            if contains_url(&choice) {
                return Err("Links can't go in text. Place a URL instead.");
            }
            choices.push(choice);
        }
        choices.truncate(4);
        if choices.len() < 2 {
            return Err("Add at least 2 choices.");
        }
        Ok(Placed::data(
            json!({ "question": question, "choices": choices }),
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
        let count = data["choices"].as_array().map_or(0, Vec::len) as i64;
        let choice = input
            .number("entry_value")
            .filter(|v| (0..count).contains(v))
            .ok_or("Pick one of the choices.")?;
        Ok(NewEntry {
            value: Some(choice),
            ..NewEntry::default()
        })
    }
}
