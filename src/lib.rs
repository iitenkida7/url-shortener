#![recursion_limit = "512"]
//! clk.jp — SQLite と Laravel for Rust で動く URL 短縮サービス。
//!
//! - `GET  /`              LP 兼 短縮 URL 生成ページ（誰でも使える）
//! - `POST /shorten`       短縮 URL を作成（乱用対策つき）
//! - `GET  /{code}`        元の URL へ転送し、クリックを記録
//! - `GET  /{code}+`       誰でも見られるアクセス解析
//! - `GET  /{code}/qr.svg` QR コード

// クレート内のテストからも `app::testing::create`（`#[laravel::test]` の既定）を使えるようにする。
extern crate self as app;

// アプリの組み立ては公式の流儀どおり `src/app.rs` に置く（クレート名 `app` と衝突しないよう別名で読む）。
#[path = "app.rs"]
mod bootstrap;
pub mod config;
pub mod console;
pub mod http;
pub mod models;
pub mod rooms;
pub mod routes;
pub mod support;
pub mod testing;

pub use crate::bootstrap::configure;
