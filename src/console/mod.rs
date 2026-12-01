//! 運用コマンド。`app` クレートの `#[command]` 関数はフレームワークが自動で登録する。
//! 本番では `fly ssh console -C "/app/clk links:block abc123"` のように使う。

mod links;
