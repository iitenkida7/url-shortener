//! 💘 相性診断：持ち主が名前を置き、来た人が自分の名前を入れると相性 % が出る（同じ組み合わせなら必ず同じ）。
//! 誰が診断したかは持ち主にだけ見える（入力欄にもそう書く）。

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::rooms::{Ctx, EntryCtx, Input, NewEntry, Placed, Plugin};
use crate::support::rooms::{MAX_NAME_CHARS, check_text};

pub struct Affinity;

/// 名前 2 つ（順不同・大文字小文字と空白は無視）から 1〜100 の相性。
pub fn score(a: &str, b: &str) -> i64 {
    let norm = |s: &str| {
        s.chars()
            .filter(|c| !c.is_whitespace())
            .flat_map(char::to_lowercase)
            .collect::<String>()
    };
    let (mut x, mut y) = (norm(a), norm(b));
    if x > y {
        std::mem::swap(&mut x, &mut y);
    }
    let digest = Sha256::digest(format!("clk.jp/affinity|{x}|{y}").as_bytes());
    // 低すぎる値は少なめに（遊びとして盛り上がる分布）。
    let raw = u16::from_be_bytes([digest[0], digest[1]]) as i64 % 100;
    if raw < 15 {
        raw + 1
    } else {
        40 + (raw - 15) * 60 / 85
    }
}

impl Plugin for Affinity {
    fn id(&self) -> &'static str {
        "affinity"
    }
    fn icon(&self) -> &'static str {
        "💘"
    }
    fn name(&self) -> &'static str {
        "Love match"
    }
    fn tagline(&self) -> &'static str {
        "Friends type their name to see how compatible you are. You see who checked."
    }
    fn action(&self) -> &'static str {
        "Make a love match"
    }
    fn gated(&self) -> bool {
        false
    }

    fn place(&self, input: &Input, _ctx: &Ctx) -> Result<Placed, &'static str> {
        let name = check_text(input.text("owner_name").as_deref(), MAX_NAME_CHARS, true)?;
        Ok(Placed::data(json!({ "name": name })))
    }

    fn accepts_entries(&self) -> bool {
        true
    }
    fn one_entry_per_visitor(&self) -> bool {
        false
    }
    fn entries_public(&self) -> bool {
        false
    }
    fn closable(&self) -> bool {
        false
    }

    fn entry(
        &self,
        data: &Value,
        input: &Input,
        _ctx: &EntryCtx,
    ) -> Result<NewEntry, &'static str> {
        let name = check_text(input.text("entry_name").as_deref(), MAX_NAME_CHARS, true)?
            .unwrap_or_default();
        let owner = data["name"].as_str().unwrap_or_default();
        Ok(NewEntry {
            value: Some(score(owner, &name)),
            name: Some(name),
            ..NewEntry::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[laravel::test]
    fn scores_are_stable_and_symmetric() {
        assert_eq!(score("ゆい", "Mio"), score("mio ", "ゆい"));
        assert!((1..=100).contains(&score("a", "b")));
    }
}
