//! 🪜 あみだくじ：線を選んで、たどった先が結果。くじ引き（誰がおごる・席替え）とおみくじ（今日の運勢）を
//! 1 つにまとめたもの。
//!
//! - 「1 本 1 人」（既定）：本物のあみだくじ。選ばれた線はもう選べない。結果はみんなに見える。
//! - 「誰でもどの線でも」：おみくじのように、それぞれが好きな線を選ぶ。見えるのは自分の結果だけ。
//!
//! 横線（はしご）は置いたときにランダムに決めて `data.rungs` に保存する。みんな同じはしごを見る。
//! 結果はサーバーがたどって決め、書き込みの `body` に行き先の番号を残す。

use rand::{Rng, RngExt};
use serde_json::{Value, json};

use crate::rooms::{Ctx, EntryCtx, Input, NewEntry, Placed, Plugin};
use crate::support::rooms::{MAX_NAME_CHARS, check_text, contains_url};

pub struct Amida;

/// 線の数（＝行き先の数）の上限。スマホの幅で読める本数。
pub const MAX_LINES: usize = 8;
/// 行き先の最大文字数。
pub const MAX_GOAL_CHARS: usize = 20;
/// はしごの段数。
pub const ROWS: usize = 9;

/// はしごをつくる：`[段, 左の線]` の一覧。同じ段で横線が隣り合わないようにし、
/// どの隣り合う 2 本のあいだにも最低 1 本は横線を入れる。
pub fn ladder(lines: usize, rng: &mut impl Rng) -> Vec<[usize; 2]> {
    let mut rungs = Vec::new();
    for row in 0..ROWS {
        let mut col = 0;
        while col + 1 < lines {
            if rng.random_bool(0.45) {
                rungs.push([row, col]);
                col += 2;
            } else {
                col += 1;
            }
        }
    }
    for col in 0..lines.saturating_sub(1) {
        if !rungs.iter().any(|r| r[1] == col) {
            // 空いている段（両隣に横線がない段）を探して足す。
            if let Some(row) = (0..ROWS).find(|row| {
                !rungs
                    .iter()
                    .any(|r| r[0] == *row && (r[1] + 1 == col || r[1] == col + 1 || r[1] == col))
            }) {
                rungs.push([row, col]);
            }
        }
    }
    rungs.sort();
    rungs
}

/// 線 `start` から上から下へたどり、着いた線の番号を返す。
pub fn trace(rungs: &[[usize; 2]], start: usize) -> usize {
    let mut col = start;
    for row in 0..ROWS {
        if rungs.contains(&[row, col]) {
            col += 1;
        } else if col > 0 && rungs.contains(&[row, col - 1]) {
            col -= 1;
        }
    }
    col
}

fn rungs_of(data: &Value) -> Vec<[usize; 2]> {
    data["rungs"]
        .as_array()
        .map(|rungs| {
            rungs
                .iter()
                .filter_map(|r| Some([r[0].as_u64()? as usize, r[1].as_u64()? as usize]))
                .collect()
        })
        .unwrap_or_default()
}

impl Plugin for Amida {
    fn id(&self) -> &'static str {
        "amida"
    }
    fn icon(&self) -> &'static str {
        "🪜"
    }
    fn name(&self) -> &'static str {
        "Amidakuji"
    }
    fn tagline(&self) -> &'static str {
        "Pick a line and follow it down. Who pays, who sits where, today's fortune…"
    }
    fn action(&self) -> &'static str {
        "Make an amidakuji"
    }
    fn gated(&self) -> bool {
        false
    }

    fn place(&self, input: &Input, _ctx: &Ctx) -> Result<Placed, &'static str> {
        let title = check_text(input.text("amida_title").as_deref(), 40, false)?;
        let goals: Vec<String> = input.list("goals").into_iter().take(MAX_LINES).collect();
        if goals.len() < 2 {
            return Err("Add at least 2 results.");
        }
        if goals
            .iter()
            .any(|g| g.chars().count() > MAX_GOAL_CHARS || contains_url(g))
        {
            return Err("Each result can be up to 20 characters.");
        }
        let free = input.text("mode").as_deref() == Some("free");
        let rungs = ladder(goals.len(), &mut rand::rng());
        Ok(Placed::data(json!({
            "title": title,
            "goals": goals,
            "free": free,
            "rows": ROWS,
            "rungs": rungs,
        })))
    }

    fn accepts_entries(&self) -> bool {
        true
    }
    fn max_entries(&self) -> u64 {
        300
    }

    fn entry(&self, data: &Value, input: &Input, ctx: &EntryCtx) -> Result<NewEntry, &'static str> {
        let lines = data["goals"].as_array().map_or(0, Vec::len);
        let free = data["free"].as_bool().unwrap_or(false);
        let Some(start) = input
            .number("line")
            .filter(|l| (0..lines as i64).contains(l))
            .map(|l| l as usize)
        else {
            return Err("Pick a line.");
        };
        if !free {
            if ctx.counts.iter().filter(|c| **c > 0).count() >= lines {
                return Err("Every line has been picked!");
            }
            if ctx.counts.get(start).copied().unwrap_or(0) > 0 {
                return Err("Someone already picked that line. Choose another!");
            }
        }
        let goal = trace(&rungs_of(data), start);
        let name = check_text(input.text("entry_name").as_deref(), MAX_NAME_CHARS, false)?;
        Ok(NewEntry {
            name,
            value: Some(start as i64),
            body: Some(goal.to_string()),
            ..NewEntry::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    #[test]
    fn every_line_reaches_a_different_goal() {
        for seed in 0..200 {
            let lines = 2 + (seed as usize % (MAX_LINES - 1));
            let rungs = ladder(lines, &mut StdRng::seed_from_u64(seed));
            let mut goals: Vec<usize> = (0..lines).map(|s| trace(&rungs, s)).collect();
            goals.sort();
            assert_eq!(goals, (0..lines).collect::<Vec<_>>(), "seed {seed}");
            // 同じ段で横線が隣り合わない
            for r in &rungs {
                assert!(!rungs.contains(&[r[0], r[1] + 1]));
            }
            // どの隣り合う 2 本のあいだにも横線がある
            for col in 0..lines - 1 {
                assert!(rungs.iter().any(|r| r[1] == col), "seed {seed} gap {col}");
            }
        }
    }

    #[test]
    fn traces_across_rungs() {
        // 段 0 で 0-1、段 1 で 1-2：0 → 1 → 2
        assert_eq!(trace(&[[0, 0], [1, 1]], 0), 2);
        assert_eq!(trace(&[[0, 0], [1, 1]], 2), 1);
        assert_eq!(trace(&[], 1), 1);
    }
}
