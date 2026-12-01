# clk.jp — 短縮URL & 公開アクセス解析

[Laravel for Rust](https://crates.io/crates/laravel-rust)（`laravel-rust` 0.1.1）+ SQLite で動く、登録不要の URL 短縮サービス。

- **`/`** — LP 兼 生成ページ。URL を貼って「短くする」だけ（`https://` は省略可）
- **`/{code}`** — 元の URL へ 302 転送し、クリックを記録
- **`/{code}+`** — 誰でも見られるアクセス解析（日別・時間帯・参照元・デバイス・ブラウザ・OS・言語）
- **`/{code}/qr.svg`** — QR コード

旧 [clk.jp](https://github.com/iitenkida7/clk.jp)（Laravel/PHP）の作り直し。

## フロントエンド

Rust 以外のビルドはしない方針なので、CDN（jsDelivr・バージョン固定・SRI つき）から読み込む。

- **Tailwind CSS v4**（`@tailwindcss/browser`）— デザイントークンは `layouts/app.html` の `@theme`、ダークモードは同じ変数の上書き。`.btn` `.card` などは `@layer components`
- **htmx 2** — 短縮フォームは `#generator` だけを差し替える（JS 無効時は通常の POST で同じ動き）。`allowEval: false` にして CSP に `unsafe-eval` を入れない

ブラウザ版 Tailwind はコンソールに「本番非推奨」の警告を出す。気になるようになったら Tailwind CLI のスタンドアロンバイナリで CSS を事前生成する形に置き換える。

## SNS での OGP（リンクカード）

短縮URLを SNS に貼ると、**転送先ページの OGP（タイトル・説明・画像）がそのまま表示される**。
X・Facebook・LINE・Slack・Discord などのプレビュー取得 bot は 302 転送を追いかけて転送先の OGP を読むため。

- bot にも人と同じく 302 で転送する（bot のアクセスは記録するがクリック数には数えない）
- `robots.txt` はクロールを許可する（X の bot は robots.txt を守るため、禁止するとカードが出ない）。解析ページは `noindex`
- プレビュー bot は少数の IP から大量に来るので、転送はページより緩い上限にしている

## 乱用対策

| 対策 | 内容 |
|---|---|
| URL ポリシー | http/https のみ。他の短縮サービス・自ドメイン・内部アドレス（localhost / プライベート IP / `.local` 等）・ID/パスワード入り URL を拒否。`BLOCKED_DOMAINS` で追加可 |
| レート制限 | 作成は IP 単位で 1 分 5 件・1 日 50 件、全体で 1 時間 600 件（画面で案内）。ページは IP 単位で 1 分 240 回、転送はその 10 倍（`Throttle`、超過は 429） |
| bot 対策 | ハニーポット欄、フォーム表示から 1.2 秒未満の送信を拒否、CSRF。任意で Cloudflare Turnstile |
| 集計の汚染防止 | bot / プレビュー取得は集計から除外、同じ訪問者の連打（1 分 3 回超）は数えない |
| プライバシー | IP は保存しない（`APP_KEY` をソルトにした不可逆ハッシュのみ） |
| 停止 | `links:block` コマンドで即停止（410 を返す） |
| ヘッダー | CSP・Referrer-Policy・Permissions-Policy、本番は HSTS（`http/middleware.rs`） |
| データ整理 | bot のクリック記録は 14 日で自動削除（サーバー内の tick、6 時間ごと） |

## ローカル開発

```bash
cp .env.example .env
cargo run -- key:generate
cargo run -- migrate
cargo run            # http://127.0.0.1:8000
cargo test
```

rustc 1.99 以上が必要。

## デプロイ（Fly.io）

構成は `engawa_prod` と同じ流儀：`fly.toml` + GitHub Actions（`.github/workflows/deploy.yml`）。
SQLite をボリューム `/data` に置くので **必ず 1 インスタンス**（CI で `fly scale count 1` を強制）。

### 初回セットアップ（ローカルで 1 回だけ）

```bash
fly apps create clk-jp
fly volumes create clk_data --region nrt --size 1 --app clk-jp

# シークレット（APP_KEY はセッション暗号化と IP ハッシュのソルト。変えると過去のユニーク判定がリセットされる）
fly secrets set APP_KEY="$(cargo run -q -- key:generate --show)" --app clk-jp
# 任意
# fly secrets set ABUSE_CONTACT=abuse@clk.jp TURNSTILE_SITE_KEY=... TURNSTILE_SECRET_KEY=... --app clk-jp

# 独自ドメイン
fly certs add clk.jp --app clk-jp      # 表示された A / AAAA レコードを DNS に設定

# デプロイ用トークン → リポジトリの Actions secret
fly tokens create deploy -a clk-jp
gh secret set FLY_API_TOKEN --repo iitenkida7/url-shortener
```

以降は `main` に push すると自動デプロイ（手動なら Actions → `deploy` → Run workflow）。
デプロイ後に `https://clk-jp.fly.dev/up` と `/` を確認する。

### 環境変数

`fly.toml` の `[env]` に既定値あり。秘密情報は `fly secrets`。

| 変数 | 既定 | 説明 |
|---|---|---|
| `APP_URL` | `https://clk.jp` | 短縮 URL の表示に使う公開 URL |
| `APP_KEY` | — | **必須（secret）** |
| `TRUSTED_PROXIES` | 私設アドレス帯 | `X-Forwarded-For` を信じるプロキシ（Fly のエッジ） |
| `COUNTRY_HEADER` | なし | 国コードのヘッダー（Cloudflare 経由なら `cf-ipcountry`） |
| `CREATE_PER_MINUTE` / `CREATE_PER_DAY` / `CREATE_GLOBAL_PER_HOUR` | 5 / 50 / 600 | 作成のレート制限 |
| `REQUESTS_PER_MINUTE` | 240 | 1 IP あたりの全リクエスト上限 |
| `BLOCKED_DOMAINS` | なし | 追加でブロックするドメイン（カンマ区切り） |
| `TURNSTILE_SITE_KEY` / `TURNSTILE_SECRET_KEY` | なし | 両方設定で Turnstile 有効 |
| `ABUSE_CONTACT` | なし | 不正報告先（フッターに表示） |
| `TRUSTED_HOSTS` | `*.fly.dev` | `APP_URL` のホスト以外に許可するホスト |
| `DISPLAY_TIMEZONE` | `Asia/Tokyo` | 解析の日付・時間帯の基準 |

## 運用

```bash
fly ssh console -C "/app/clk links:recent --limit 50"     # 最近作られたリンク
fly ssh console -C "/app/clk links:block abc123"          # 1 件停止
fly ssh console -C "/app/clk links:block abc123 --creator" # 同じ作成者のリンクを全停止
fly ssh console -C "/app/clk links:block example.com --host" # 宛先ドメインごと停止
fly ssh console -C "/app/clk links:unblock abc123"        # 解除
fly ssh console -C "sqlite3 /data/clk.sqlite"              # 直接 SQL
```

バックアップ：`fly ssh sftp get /data/clk.sqlite`（ボリュームのスナップショットも Fly 側で日次取得される）。

## 構成

Laravel for Rust の流儀に沿った構成。アプリ本体はライブラリクレート `app`、バイナリ `clk` は `app::configure().run()` だけ。

```
src/
  main.rs                 エントリポイント（app::configure().run()）
  lib.rs                  クレート `app`
  app.rs                  Application::configure() の組み立て（ミドルウェア・ビュー・ルート・マイグレーション）
  config.rs               設定セクション `Shortener`（#[derive(Section)]、自動で登録）
  routes/web.rs           web ルート（Throttle つき）
  http/
    controllers/          home（LP・作成）/ links（転送・QR）/ stats（解析）
    requests/             フォーム入力（#[laravel::input]）
    resources.rs          ビューに渡す形
  models/                 Link / Click（#[model]）
  console/links.rs        #[command] 関数（links:block / unblock / recent、自動で登録）
  http/middleware.rs      セキュリティヘッダー（#[middleware]）
  support/                abuse（乱用対策）/ analytics（UA 判定・集計）/ format（ビュー用フィルター）/ maintenance（定期整理）
  testing.rs              テスト用アプリ（#[laravel::test] が使う。インメモリ SQLite + refresh_database）
database/migrations/      マイグレーション
resources/views/          MiniJinja テンプレート（LP・解析・410、errors/ に 404・419・429・4xx・5xx）
tests/                    HTTP・コンソールの機能テスト
```

- クライアント IP はフレームワークの `request.ip()`（`trust_proxies` で Fly のエッジを信頼）
- `host`・`abuse_contact` は `ViewConfig::share` で全ビューに共有
- `app` クレートの設定セクション・コマンドはフレームワークが自動で見つける（`discover` 呼び出し不要）
