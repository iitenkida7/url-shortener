//! （引退：あみだくじに統合。置いてある部屋のためだけに残す）
//! 🎲 くじ引き：罰ゲーム・席替え・誰がおごる。1 人 1 回。「なくなり次第終了」モードでは引いた項目が減る。

use rand::Rng;
use serde_json::{Value, json};

use crate::rooms::{Ctx, EntryCtx, Input, NewEntry, Placed, Plugin};
use crate::support::rooms::{MAX_NAME_CHARS, check_text, contains_url};

pub struct Lottery;

impl Plugin for Lottery {
    fn id(&self) -> &'static str {
        "lottery"
    }
    fn icon(&self) -> &'static str {
        "🎲"
    }
    fn name(&self) -> &'static str {
        "Lucky draw"
    }
    fn tagline(&self) -> &'static str {
        "Who pays? Who sits where? Everyone draws once, and the results are public."
    }
    fn action(&self) -> &'static str {
        "Make a lucky draw"
    }
    fn gated(&self) -> bool {
        false
    }
    fn listed(&self) -> bool {
        false
    }

    fn place(&self, input: &Input, _ctx: &Ctx) -> Result<Placed, &'static str> {
        let items: Vec<String> = input.list("items").into_iter().take(10).collect();
        if items.len() < 2 {
            return Err("Add at least 2 items.");
        }
        if items
            .iter()
            .any(|i| i.chars().count() > 30 || contains_url(i))
        {
            return Err("Each item can be up to 30 characters.");
        }
        let deck = input.text("mode").as_deref() == Some("deck");
        Ok(Placed::data(json!({ "items": items, "deck": deck })))
    }

    fn accepts_entries(&self) -> bool {
        true
    }

    fn entry(&self, data: &Value, input: &Input, ctx: &EntryCtx) -> Result<NewEntry, &'static str> {
        let count = data["items"].as_array().map_or(0, Vec::len);
        let deck = data["deck"].as_bool().unwrap_or(false);
        let left: Vec<usize> = (0..count)
            .filter(|i| !deck || ctx.counts.get(*i).copied().unwrap_or(0) == 0)
            .collect();
        if left.is_empty() {
            return Err("Everything has been drawn!");
        }
        let pick = left[rand::thread_rng().gen_range(0..left.len())] as i64;
        let name = check_text(input.text("entry_name").as_deref(), MAX_NAME_CHARS, false)?;
        Ok(NewEntry {
            name,
            value: Some(pick),
            ..NewEntry::default()
        })
    }
}
