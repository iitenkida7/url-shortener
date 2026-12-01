#!/bin/sh
set -e

# serve の前にマイグレーションを流す（SQLite は /data ボリューム上）。
if [ "$1" = "serve" ]; then
  /app/clk migrate --force --no-interaction
fi

exec /app/clk "$@"
