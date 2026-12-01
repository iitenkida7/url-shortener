//! テスト用のアプリケーション。`#[laravel::test]` が `app::testing::create` として使う。
//! テストごとにインメモリ SQLite をマイグレーションし、変更はロールバックされる。

use laravel::Application;

pub fn create() -> Application {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_URL", "https://clk.test"),
            ("DATABASE_URL", "sqlite::memory:"),
            ("DB_MAX_CONNECTIONS", "1"),
        ])
        .refresh_database()
        .create()
}
