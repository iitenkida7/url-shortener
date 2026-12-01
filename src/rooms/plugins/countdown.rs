//! ⏰ カウントダウン：誕生日・ライブ・卒業式まで。来た人は「一緒に待ってる」を押せて、0 になったら「〇人で迎えた」。

use serde_json::{Value, json};

use crate::rooms::{Ctx, EntryCtx, Input, NewEntry, Placed, Plugin};
use crate::support::rooms::{MAX_NAME_CHARS, check_opens_at, check_text};

pub struct Countdown;

impl Plugin for Countdown {
    fn id(&self) -> &'static str {
        "countdown"
    }
    fn icon(&self) -> &'static str {
        "⏰"
    }
    fn name(&self) -> &'static str {
        "Countdown"
    }
    fn tagline(&self) -> &'static str {
        "Count down to a birthday, a concert or graduation — together."
    }
    fn action(&self) -> &'static str {
        "Count down together"
    }
    fn gated(&self) -> bool {
        false
    }

    fn place(&self, input: &Input, ctx: &Ctx) -> Result<Placed, &'static str> {
        let title = check_text(input.text("cd_title").as_deref(), 40, true)?;
        let at = check_opens_at(input.text("cd_at").as_deref(), ctx.settings)?
            .ok_or("Pick a valid date and time.")?;
        Ok(Placed::data(
            json!({ "title": title, "at": at.to_string() }),
        ))
    }

    fn accepts_entries(&self) -> bool {
        true
    }
    fn closable(&self) -> bool {
        false
    }

    fn entry(
        &self,
        _data: &Value,
        input: &Input,
        _ctx: &EntryCtx,
    ) -> Result<NewEntry, &'static str> {
        let name = check_text(input.text("entry_name").as_deref(), MAX_NAME_CHARS, false)?;
        Ok(NewEntry {
            name,
            value: Some(1),
            ..NewEntry::default()
        })
    }
}
