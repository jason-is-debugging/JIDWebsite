#!/usr/bin/env bash
# 全栈在统一内存上限下的实测 —— 模拟真实的低配机器。
#
# 用 systemd-run --user --scope -p MemoryMax=N 把
#   后端 + nginx（+ postgres）放进**同一个 cgroup**，共用 N MB 内存上限。
# 超出即被内核 OOM kill —— 这是真实约束，不是估算。
#
# 用法：./measure-fullstack-under-limit.sh <总内存MB> <sqlite|postgres>

set -uo pipefail

LIMIT_MB="${1:-256}"
DB="${2:-sqlite}"
WORK=/tmp/jidtest
PGBIN=/tmp/pgprefix/bin
PGDATA=/tmp/pgdata
BIN=/home/jason/CodeProject/JIDWebsite/agent_outputs/infra/scripts/jid-backend-release
PORT=8787

green() { printf '\033[32m%s\033[0m\n' "$*"; }
red()   { printf '\033[31m%s\033[0m\n' "$*"; }

kill $(pgrep -f jid-backend-release) 2>/dev/null
/tmp/nginxprefix/sbin/nginx -s quit 2>/dev/null
sleep 2

rm -f "$WORK/test.db" && touch "$WORK/test.db"

DB_URL="sqlite:////tmp/jidtest/test.db"
if [ "$DB" = "postgres" ]; then
  python3 - "$PGDATA/postgresql.conf" <<'PY'
import sys
p = sys.argv[1]; s = open(p).read().split('# ---- 低配测量配置 ----')[0]
s += "\n# ---- 低配测量配置 ----\nshared_buffers = 32MB\nmax_connections = 20\nwork_mem = 1MB\nmaintenance_work_mem = 16MB\neffective_cache_size = 64MB\n"
open(p,'w').write(s)
PY
  $PGBIN/pg_ctl -D $PGDATA -l $PGDATA/server.log start > /dev/null 2>&1
  sleep 5
  dropdb -U jid --if-exists jidtest 2>/dev/null
  createdb -U jid jidtest 2>/dev/null
  DB_URL="postgres://jid@127.0.0.1:5432/jidtest"
fi

# nginx 先以 daemon 模式起来（会脱离 scope，但常驻内存只有 3-5MB，单列）
/tmp/nginxprefix/sbin/nginx -c /tmp/nginxprefix/conf/lim.conf 2>/dev/null
sleep 1

cd /home/jason/CodeProject/JIDWebsite/backend

systemd-run --user --scope --quiet -p "MemoryMax=${LIMIT_MB}M" -p "MemorySwapMax=0" \
  env DATABASE_URL="$DB_URL" APP_ORIGIN="http://127.0.0.1:$PORT" \
  APP_HOST=127.0.0.1 APP_PORT=$PORT \
  STATIC_DIR=/home/jason/CodeProject/JIDWebsite/frontend/dist \
  STORAGE_DIR="$WORK/storage" DATABASE_MAX_CONNECTIONS=10 LOG_LEVEL=info \
  "$BIN" > "$WORK/full.log" 2>&1 &

sleep 6

PID=$(pgrep -f jid-backend-release | head -1)
if [ -z "$PID" ]; then
  red "  后端未存活（上限 ${LIMIT_MB}MB）"
  grep -oiE "out of memory|oom|Killed" "$WORK/full.log" | head -2
  tail -3 "$WORK/full.log"
  exit 1
fi

CG=$(cat /proc/$PID/cgroup | grep -oE "0::.*" | cut -d: -f3)
HEALTH=$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:$PORT/api/health")
NGX=$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:8081/")
API=$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:8081/api/site-config")

peak() { [ -n "${CG:-}" ] && [ -d "/sys/fs/cgroup$CG" ] && cat "/sys/fs/cgroup$CG/memory.peak" 2>/dev/null || echo 0; }
cur()  { [ -n "${CG:-}" ] && [ -d "/sys/fs/cgroup$CG" ] && cat "/sys/fs/cgroup$CG/memory.current" 2>/dev/null || echo 0; }

if [ "$HEALTH" = "200" ]; then
  green "  上限 ${LIMIT_MB}MB => 健康检查 200 | nginx 首页 $NGX | nginx API $API"
  echo "  cgroup 当前 $(( $(cur) /1024/1024 )) MB / 峰值 $(( $(peak) /1024/1024 )) MB (上限 ${LIMIT_MB} MB)"

  curl -s -X POST "http://127.0.0.1:$PORT/api/setup/admin" -H 'Content-Type: application/json' \
    -H "Origin: http://127.0.0.1:$PORT" \
    -d '{"username":"admin","password":"TestPass123456!","password_confirm":"TestPass123456!"}' -o /dev/null
  curl -s -c "$WORK/cookies.txt" -X POST "http://127.0.0.1:$PORT/api/auth/login" \
    -H 'Content-Type: application/json' -H "Origin: http://127.0.0.1:$PORT" \
    -d '{"username":"admin","password":"TestPass123456!"}' -o /dev/null
  SAVE=$(curl -s -b "$WORK/cookies.txt" -X PUT "http://127.0.0.1:$PORT/api/admin/site-config" \
    -H 'Content-Type: application/json' -H "Origin: http://127.0.0.1:$PORT" \
    -d '{"site_name":"My Site","slogan":"hi","about_md":"# hi","social_links":[],"home":{"show_blog":true,"show_drive":true,"blog_count":5,"drive_count":5}}' -o /dev/null -w '%{http_code}')
  UP=$(curl -s -b "$WORK/cookies.txt" -X POST "http://127.0.0.1:$PORT/api/admin/site-assets" \
    -H "Origin: http://127.0.0.1:$PORT" -F "file=@$WORK/test5m.png;type=image/png" \
    -o /dev/null -w '%{http_code}')
  echo "  业务流: 保存草稿 $SAVE | 4MiB 上传 $UP | cgroup 峰值 $(( $(peak) /1024/1024 )) MB"

  for i in $(seq 1 50); do curl -s -o /dev/null "http://127.0.0.1:8081/api/site-config" & done; wait
  sleep 2
  echo "  50 并发后 cgroup 峰值: $(( $(peak) /1024/1024 )) MB / ${LIMIT_MB} MB"
  TOT=$(ps -eo rss,comm | awk '/postgres|nginx|jid-backend/{s+=$1} END {printf "%.0f", s/1024}')
  echo "  全进程 RSS 合计（含未受 cgroup 限制的 nginx/postgres）: ${TOT} MB"
else
  red "  上限 ${LIMIT_MB}MB => 健康检查 $HEALTH (失败)"
  grep -oiE "out of memory|oom|Killed" "$WORK/full.log" | head -2
  tail -3 "$WORK/full.log"
fi

kill $(pgrep -f jid-backend-release) 2>/dev/null
