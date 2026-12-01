/// 短縮フォームの入力。URL の中身は `support::abuse::check_url` が判定する
/// （`https://` の省略を許すため、組み込みの `url` ルールは使わない）。
#[laravel::input]
#[validate(anyone)]
pub struct ShortenRequest {
    #[validate(max_length(2048))]
    pub url: Option<String>,
    /// ハニーポット。人には見えない欄で、bot だけが埋める。
    pub website: Option<String>,
    /// Cloudflare Turnstile のトークン（有効時のみ）。
    #[serde(rename = "cf-turnstile-response")]
    pub turnstile: Option<String>,
}
