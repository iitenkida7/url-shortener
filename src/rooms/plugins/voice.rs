//! 🎙 音声メッセージ：書いた言葉を、選んだ声で読み上げる。
//! 音声ファイルは作らない（ブラウザの読み上げ機能で再生時に生成するのでディスクを使わない）。

use serde_json::json;

use crate::rooms::{Ctx, Input, Placed, Plugin};
use crate::support::rooms::check_text;

pub struct Voice;

/// 声のプリセット：(id, 名前の翻訳キー, 高さ, 速さ)。
pub const VOICES: &[(&str, &str, f32, f32)] = &[
    ("normal", "Normal", 1.0, 1.0),
    ("cute", "Cute", 1.8, 1.1),
    ("low", "Deep", 0.4, 0.9),
    ("robot", "Robot", 0.1, 0.8),
    ("fast", "Rapid-fire", 1.2, 1.9),
    ("sleepy", "Sleepy", 0.8, 0.6),
];

pub const MAX_VOICE_CHARS: usize = 200;

impl Plugin for Voice {
    fn id(&self) -> &'static str {
        "voice"
    }
    fn icon(&self) -> &'static str {
        "🎙"
    }
    fn name(&self) -> &'static str {
        "Voice message"
    }
    fn tagline(&self) -> &'static str {
        "Type it, pick a voice, and it gets read out loud."
    }
    fn action(&self) -> &'static str {
        "Send a voice message"
    }

    fn place(&self, input: &Input, _ctx: &Ctx) -> Result<Placed, &'static str> {
        let text = check_text(input.text("voice_text").as_deref(), MAX_VOICE_CHARS, true)?;
        let (id, _, pitch, rate) = input
            .text("voice")
            .and_then(|v| VOICES.iter().find(|(id, ..)| *id == v))
            .copied()
            .unwrap_or(VOICES[0]);
        Ok(Placed::data(
            json!({ "text": text, "voice": id, "pitch": pitch, "rate": rate }),
        ))
    }
}
