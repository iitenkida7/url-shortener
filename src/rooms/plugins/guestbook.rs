//! 🖊 寄せ書き：URL を知ってる人が 1 人 1 行ずつ書ける。持ち主が締め切ると確定。

use serde_json::{Value, json};

use crate::rooms::{Ctx, EntryCtx, Input, NewEntry, Placed, Plugin};
use crate::support::rooms::{
    MAX_ENTRY_CHARS, MAX_NAME_CHARS, MAX_TITLE_CHARS, check_stickers, check_text,
};

pub struct Guestbook;

impl Plugin for Guestbook {
    fn id(&self) -> &'static str {
        "guestbook"
    }
    fn icon(&self) -> &'static str {
        "🖊"
    }
    fn name(&self) -> &'static str {
        "Message board"
    }
    fn tagline(&self) -> &'static str {
        "Everyone with the link writes one line. Perfect for birthdays."
    }
    fn action(&self) -> &'static str {
        "Collect messages"
    }

    fn place(&self, input: &Input, _ctx: &Ctx) -> Result<Placed, &'static str> {
        let title = check_text(input.text("title").as_deref(), MAX_TITLE_CHARS, true)?;
        Ok(Placed::data(json!({ "title": title })))
    }

    fn accepts_entries(&self) -> bool {
        true
    }

    fn entry(
        &self,
        _data: &Value,
        input: &Input,
        _ctx: &EntryCtx,
    ) -> Result<NewEntry, &'static str> {
        let name = check_text(input.text("entry_name").as_deref(), MAX_NAME_CHARS, false)?;
        let body = check_text(input.text("entry_body").as_deref(), MAX_ENTRY_CHARS, true)?;
        let sticker = check_stickers(&input.list("entry_sticker"))?;
        Ok(NewEntry {
            name,
            body,
            sticker,
            value: None,
        })
    }
}
