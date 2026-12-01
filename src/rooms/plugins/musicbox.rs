//! 🎵 オルゴール：鍵盤をタップして作った（またはプリセットの）メロディが、ブラウザで鳴る。
//! 音声ファイルは作らない（Web Audio で再生時に合成する）。プリセットは著作権の切れた曲だけ。

use serde_json::json;

use crate::rooms::{Ctx, Input, Placed, Plugin};
use crate::support::rooms::{MAX_ENTRY_CHARS, check_text};

pub struct MusicBox;

pub const MAX_NOTES: usize = 96;

/// (id, 名前の翻訳キー, 音符)。`-` は休符。
pub const PRESETS: &[(&str, &str, &str)] = &[
    (
        "birthday",
        "Happy Birthday",
        "G4 G4 A4 G4 C5 B4 - G4 G4 A4 G4 D5 C5 - G4 G4 G5 E5 C5 B4 A4 - F5 F5 E5 C5 D5 C5",
    ),
    (
        "twinkle",
        "Twinkle Twinkle Little Star",
        "C4 C4 G4 G4 A4 A4 G4 - F4 F4 E4 E4 D4 D4 C4 - G4 G4 F4 F4 E4 E4 D4 - G4 G4 F4 F4 E4 E4 D4",
    ),
    (
        "joy",
        "Ode to Joy",
        "E4 E4 F4 G4 G4 F4 E4 D4 C4 C4 D4 E4 E4 D4 D4 - E4 E4 F4 G4 G4 F4 E4 D4 C4 C4 D4 E4 D4 C4 C4",
    ),
];

/// 「C4 D#5 - …」形式か（音名 A〜G、任意の #、オクターブ 3〜6、または休符 -）。
fn valid_notes(notes: &str) -> bool {
    let tokens: Vec<&str> = notes.split_whitespace().collect();
    !tokens.is_empty()
        && tokens.len() <= MAX_NOTES
        && tokens.iter().all(|t| {
            if *t == "-" {
                return true;
            }
            let mut chars = t.chars();
            let (Some(name), rest) = (chars.next(), chars.as_str()) else {
                return false;
            };
            let rest = rest.strip_prefix('#').unwrap_or(rest);
            ('A'..='G').contains(&name) && matches!(rest, "3" | "4" | "5" | "6")
        })
}

impl Plugin for MusicBox {
    fn id(&self) -> &'static str {
        "musicbox"
    }
    fn icon(&self) -> &'static str {
        "🎵"
    }
    fn name(&self) -> &'static str {
        "Music box"
    }
    fn tagline(&self) -> &'static str {
        "Tap out a melody (or pick a classic) and it plays like a music box."
    }
    fn action(&self) -> &'static str {
        "Compose a melody"
    }

    fn place(&self, input: &Input, _ctx: &Ctx) -> Result<Placed, &'static str> {
        let notes = match input
            .text("preset")
            .as_deref()
            .and_then(|p| PRESETS.iter().find(|(id, ..)| *id == p))
        {
            Some((_, _, notes)) if input.text("notes").is_none() => (*notes).to_owned(),
            _ => input.text("notes").unwrap_or_default(),
        };
        let notes = notes.split_whitespace().collect::<Vec<_>>().join(" ");
        if !valid_notes(&notes) {
            return Err("Tap a melody on the keyboard (up to 96 notes).");
        }
        let title = check_text(input.text("song_title").as_deref(), 40, false)?;
        let message = check_text(input.text("mb_message").as_deref(), MAX_ENTRY_CHARS, false)?;
        Ok(Placed::data(
            json!({ "notes": notes, "title": title, "message": message }),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[laravel::test]
    fn validates_notes() {
        for (_, _, notes) in PRESETS {
            assert!(valid_notes(notes));
        }
        assert!(valid_notes("C4 D#5 - G6"));
        assert!(!valid_notes(""));
        assert!(!valid_notes("H4"));
        assert!(!valid_notes("C9"));
        assert!(!valid_notes(&"C4 ".repeat(97)));
    }
}
