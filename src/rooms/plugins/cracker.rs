//! 🎉 お祝いクラッカー：みんなで連打して「おめでとう」を送る。合計と、たくさん祝った上位 3 人を表示。

use serde_json::{Value, json};

use crate::rooms::{Ctx, EntryCtx, Input, NewEntry, Placed, Plugin};
use crate::support::rooms::{MAX_ENTRY_CHARS, MAX_NAME_CHARS, check_text};

pub struct Cracker;

/// 1 回の送信で数える最大の連打数。
pub const MAX_TAPS_PER_POST: i64 = 50;

impl Plugin for Cracker {
    fn id(&self) -> &'static str {
        "cracker"
    }
    fn icon(&self) -> &'static str {
        "🎉"
    }
    fn name(&self) -> &'static str {
        "Party popper"
    }
    fn tagline(&self) -> &'static str {
        "Everyone mashes the button to send congrats. Watch the counter go up."
    }
    fn action(&self) -> &'static str {
        "Celebrate someone"
    }
    fn gated(&self) -> bool {
        false
    }

    fn place(&self, input: &Input, _ctx: &Ctx) -> Result<Placed, &'static str> {
        let honoree = check_text(input.text("honoree").as_deref(), MAX_NAME_CHARS, true)?;
        let message = check_text(
            input.text("cracker_message").as_deref(),
            MAX_ENTRY_CHARS,
            false,
        )?;
        Ok(Placed::data(
            json!({ "honoree": honoree, "message": message }),
        ))
    }

    fn accepts_entries(&self) -> bool {
        true
    }
    fn accumulates(&self) -> bool {
        true
    }
    fn closable(&self) -> bool {
        false
    }
    fn max_entries(&self) -> u64 {
        1000
    }

    fn entry(
        &self,
        _data: &Value,
        input: &Input,
        _ctx: &EntryCtx,
    ) -> Result<NewEntry, &'static str> {
        let taps = input
            .number("entry_value")
            .unwrap_or(1)
            .clamp(1, MAX_TAPS_PER_POST);
        let name = check_text(input.text("entry_name").as_deref(), MAX_NAME_CHARS, false)?;
        Ok(NewEntry {
            name,
            value: Some(taps),
            ..NewEntry::default()
        })
    }
}
