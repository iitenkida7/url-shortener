# syntax=docker/dockerfile:1

# ---- build ----
FROM rust:1.100-bookworm AS build
WORKDIR /app

# 依存だけ先にビルドしてキャッシュする。
COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo "fn main() {}" > src/main.rs \
 && cargo build --release --locked \
 && rm -rf src target/release/deps/url_shortener* target/release/url-shortener*

COPY src ./src
COPY database ./database
COPY resources ./resources
RUN cargo build --release --locked

# ---- runtime ----
FROM debian:bookworm-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates tzdata sqlite3 \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 --home /app app \
 && mkdir -p /data && chown app /data

WORKDIR /app
COPY --from=build /app/target/release/url-shortener /app/clk
COPY resources ./resources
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
