//! 🔗 URL：好きな言葉の短縮 URL。開け方を付けなければそのまま転送（SNS の OGP も引き継ぐ）。

use serde_json::json;

use crate::rooms::{Ctx, Input, Placed, Plugin};
use crate::support::abuse;

pub struct Url;

impl Plugin for Url {
    fn id(&self) -> &'static str {
        "url"
    }
    fn icon(&self) -> &'static str {
        "🔗"
    }
    fn name(&self) -> &'static str {
        "Link"
    }
    fn tagline(&self) -> &'static str {
        "A short link with the name you chose."
    }
    fn action(&self) -> &'static str {
        "Make a short link"
    }

    fn place(&self, input: &Input, ctx: &Ctx) -> Result<Placed, &'static str> {
        let (url, host) = abuse::check_url(
            ctx.settings,
            input.text("url").as_deref().unwrap_or_default(),
        )?;
        Ok(Placed {
            data: json!({}),
            redirect: Some((url, host)),
        })
    }
}
