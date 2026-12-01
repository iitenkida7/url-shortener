//! 💌 手紙：ひとことを置く。開け方（タイムカプセル・一度きり・合言葉）と相性がいい。

use serde_json::json;

use crate::rooms::{Ctx, Input, Placed, Plugin};
use crate::support::rooms::{MAX_TEXT_CHARS, check_text};

pub struct Letter;

/// 差出人の最大文字数。
pub const MAX_FROM_CHARS: usize = 20;

pub const PAPERS: &[&str] = &["pink", "lavender", "mint", "lemon", "night"];

impl Plugin for Letter {
    fn id(&self) -> &'static str {
        "letter"
    }
    fn icon(&self) -> &'static str {
        "💌"
    }
    fn name(&self) -> &'static str {
        "Letter"
    }
    fn tagline(&self) -> &'static str {
        "Leave a message only people with the link can read."
    }
    fn action(&self) -> &'static str {
        "Write a letter"
    }

    fn place(&self, input: &Input, _ctx: &Ctx) -> Result<Placed, &'static str> {
        let body = check_text(input.text("body").as_deref(), MAX_TEXT_CHARS, true)?;
        let paper = input
            .text("paper")
            .filter(|p| PAPERS.contains(&p.as_str()))
            .unwrap_or_else(|| PAPERS[0].to_owned());
        // 差出人は任意。空なら「ひみつ」と表示する。
        let from = check_text(input.text("from").as_deref(), MAX_FROM_CHARS, false)?;
        Ok(Placed::data(
            json!({ "body": body, "paper": paper, "from": from }),
        ))
    }
}
