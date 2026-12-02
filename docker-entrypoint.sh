#!/bin/sh
# 起動のたびにマイグレーションを流してから、サーバー（定期掃除の tick も同じプロセス）を起動する。
set -e
/app/app migrate --force
exec /app/app "$@"
