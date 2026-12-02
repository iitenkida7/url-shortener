# syntax=docker/dockerfile:1

# ---- build ----
FROM golang:1.27-trixie AS build
WORKDIR /src

COPY go.mod go.sum ./
RUN go mod download

COPY . .
RUN CGO_ENABLED=0 go build -trimpath -ldflags="-s -w" -o /out/app . \
 && env -u OTEL_EXPORTER_OTLP_TRACES_ENDPOINT OTEL_SDK_DISABLED=true /out/app list > /dev/null

# ---- runtime ----
FROM debian:trixie-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates tzdata sqlite3 curl \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 --home /app app \
 && mkdir -p /data /app/storage/app /app/storage/logs /app/public \
 && chown -R app /data /app/storage

WORKDIR /app
COPY --from=build /out/app /app/app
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
    DATABASE_URL=sqlite:///data/clk.sqlite \
    SESSION_DRIVER=database \
    CACHE_STORE=database \
    DISPLAY_TIMEZONE=Asia/Tokyo \
    LOG_CHANNEL=stderr

USER app
EXPOSE 8080
ENTRYPOINT ["/app/docker-entrypoint.sh"]
