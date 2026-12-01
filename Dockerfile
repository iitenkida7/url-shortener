# syntax=docker/dockerfile:1

# ---- build ----
FROM rust:1.100-bookworm AS build
WORKDIR /app

# 依存だけ先にビルドしてキャッシュする（空の lib / main でビルド）。
COPY Cargo.toml Cargo.lock ./
RUN mkdir src \
 && echo "fn main() {}" > src/main.rs \
 && touch src/lib.rs \
 && cargo build --release --locked \
 && rm -rf src

COPY src ./src
COPY database ./database
COPY resources ./resources
COPY lang ./lang
# COPY したファイルの更新時刻はダミーより古いことがあり、そのままだと再ビルドされない。
RUN touch src/main.rs src/lib.rs \
 && cargo build --release --locked \
 && ./target/release/clk list > /dev/null

# ---- runtime ----
FROM debian:bookworm-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates tzdata sqlite3 fonts-noto-color-emoji curl \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 --home /app app \
 && mkdir -p /data && chown app /data

WORKDIR /app
COPY --from=build /app/target/release/clk /app/clk
COPY resources ./resources
# OG 画像用の丸ゴシック（SIL OFL）。リポジトリには入れず、ビルド時に取得する。
RUN mkdir -p resources/fonts \
 && curl -fsSL -o resources/fonts/ZenMaruGothic-Black.ttf \
      https://raw.githubusercontent.com/google/fonts/main/ofl/zenmarugothic/ZenMaruGothic-Black.ttf
COPY docker-entrypoint.sh /app/docker-entrypoint.sh

ENV APP_ENV=production \
    APP_DEBUG=false \
    APP_BASE_PATH=/app \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8080 \
    DATABASE_URL=sqlite:///data/clk.sqlite?mode=rwc \
    DISPLAY_TIMEZONE=Asia/Tokyo \
    LOG_CHANNEL=stderr

USER app
EXPOSE 8080
ENTRYPOINT ["/app/docker-entrypoint.sh"]
CMD ["serve"]
