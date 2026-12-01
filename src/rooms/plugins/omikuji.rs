//! （引退：あみだくじに統合。置いてある部屋のためだけに残す）
//! 🔮 おみくじ：持ち主が作るオリジナルおみくじ。1 日 1 回、その日のその人の結果は決まっている。
//! 運勢の出方は「ふつう / 大吉だらけ / 凶しか出ない」から選べる。

use serde_json::json;

use crate::rooms::{Ctx, Input, Placed, Plugin};
use crate::support::rooms::{check_text, contains_url};

pub struct Omikuji;

/// 運勢（翻訳キー）。大吉 → 大凶。
pub const RANKS: &[&str] = &[
    "Great blessing",
    "Middle blessing",
    "Small blessing",
    "Blessing",
    "Future blessing",
    "Curse",
    "Great curse",
];

/// 100 回分の出方の表（RANKS の添字）。
fn table(luck: &str) -> Vec<u8> {
    let weights: [u8; 7] = match luck {
        "lucky" => [55, 20, 10, 10, 5, 0, 0],
        "cursed" => [0, 0, 0, 0, 0, 70, 30],
        _ => [15, 20, 20, 20, 12, 10, 3],
    };
    weights
        .iter()
        .enumerate()
        .flat_map(|(rank, w)| std::iter::repeat_n(rank as u8, *w as usize))
        .collect()
}

impl Plugin for Omikuji {
    fn id(&self) -> &'static str {
        "omikuji"
    }
    fn icon(&self) -> &'static str {
        "🔮"
    }
    fn name(&self) -> &'static str {
        "Fortune slips"
    }
    fn tagline(&self) -> &'static str {
        "Write your own fortunes. Everyone gets one draw a day."
    }
    fn action(&self) -> &'static str {
        "Make fortune slips"
    }
    fn gated(&self) -> bool {
        false
    }
    fn listed(&self) -> bool {
        false
    }

    fn place(&self, input: &Input, _ctx: &Ctx) -> Result<Placed, &'static str> {
        let title = check_text(input.text("omikuji_title").as_deref(), 40, false)?;
        let fortunes: Vec<String> = input.list("fortunes").into_iter().take(10).collect();
        if fortunes.is_empty() {
            return Err("Write at least one fortune.");
        }
        if fortunes
            .iter()
            .any(|f| f.chars().count() > 60 || contains_url(f))
        {
            return Err("Each fortune can be up to 60 characters.");
        }
        let luck = input
            .text("luck")
            .filter(|l| ["normal", "lucky", "cursed"].contains(&l.as_str()))
            .unwrap_or_else(|| "normal".into());
        Ok(Placed::data(
            json!({ "title": title, "fortunes": fortunes, "ranks": RANKS, "table": table(&luck), "luck": luck }),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[laravel::test]
    fn tables_have_100_slots() {
        for luck in ["normal", "lucky", "cursed"] {
            assert_eq!(table(luck).len(), 100);
        }
        assert!(table("cursed").iter().all(|r| *r >= 5));
    }
}
