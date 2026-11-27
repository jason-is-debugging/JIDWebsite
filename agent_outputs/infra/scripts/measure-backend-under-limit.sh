#!/usr/bin/env bash
# 在受控内存上限下启动后端，验证低配环境的可行性。
#
# 用 systemd-run --user --scope -p MemoryMax=N 施加**真正的内存上限**（cgroup v2），
# 超出即触发 OOM kill —— 这比 prlimit --as 真实（后者会因线程栈预留而启动失败）。
#
# 用法：./measure-backend-under-limit.sh <内存上限MB> [数据库URL]

set -uo pipefail

LIMIT_MB="${1:-256}"
DB_URL="${2:-sqlite:////tmp/jidtest/test.db}"
BIN="${BIN:-/home/jason/CodeProject/JIDWebsite/agent_outputs/infra/scripts/jid-backend-release}"
WORK=/tmp/jidtest
PORT=8787

green() { printf '\033[32m%s\033[0m\n' "$*"; }
red()   { printf '\033[31m%s\033[0m\n' "$*"; }

kill $(pgrep -f jid-backend-release) 2>/dev/null
sleep 1
rm -f "$WORK/test.db" && touch "$WORK/test.db"

cd /home/jason/CodeProject/JIDWebsite/backend

systemd-run --user --scope --quiet \
  -p "MemoryMax=${LIMIT_MB}M" \
  -p "MemorySwapMax=0" \
  env \
  DATABASE_URL="$DB_URL" \
  APP_ORIGIN="http://127.0.0.1:${PORT}" \
  APP_HOST=127.0.0.1 APP_PORT=$PORT \
  STATIC_DIR=/home/jason/CodeProject/JIDWebsite/frontend/dist \
  STORAGE_DIR="$WORK/storage" \
  DATABASE_MAX_CONNECTIONS=10 LOG_LEVEL=info \
  "$BIN" > "$WORK/limit.log" 2>&1 &

sleep 5

PID=$(pgrep -f jid-backend-release | head -1)
if [ -z "$PID" ]; then
  red "  上限 ${LIMIT_MB}MB => 进程未能存活"
  grep -oE "Memory cgroup out of memory|Killed|oom|panic.*" "$WORK/limit.log" | head -2
  exit 1
fi

# cgroup 里的实际用量
CG=$(cat /proc/$PID/cgroup 2>/dev/null | grep -oE "0::.*" | cut -d: -f3)
if [ -n "$CG" ] && [ -d "/sys/fs/cgroup$CG" ]; then
  CUR=$(cat "/sys/fs/cgroup$CG/memory.current" 2>/dev/null)
  PEAK=$(cat "/sys/fs/cgroup$CG/memory.peak" 2>/dev/null)
  echo "  cgroup 内存: 当前 $((CUR/1024/1024)) MB / 上限 ${LIMIT_MB}MB / 峰值 $((PEAK/1024/1024)) MB"
fi

CODE=$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:${PORT}/api/health")
RSS=$(grep VmRSS /proc/$PID/status | awk '{print $2}')
HWM=$(grep VmHWM /proc/$PID/status | awk '{print $2}')

if [ "$CODE" = "200" ]; then
  green "  上限 ${LIMIT_MB}MB => 健康检查 200  (RSS $((RSS/1024))MB, HWM $((HWM/1024))MB)"

  # 在受限环境里跑一轮真实请求
  ok=0
  for i in $(seq 1 20); do
    c=$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:${PORT}/api/site-config")
    [ "$c" = "200" ] || [ "$c" = "404" ] && ok=$((ok+1))
  done
  echo "    20 次请求成功 $ok/20，HWM 现在 $(grep VmHWM /proc/$PID/status | awk '{print $2}') kB"

  # 上传测试
  if [ -f "$WORK/test5m.png" ]; then
    curl -s -c "$WORK/cookies.txt" -X POST "http://127.0.0.1:${PORT}/api/auth/login" \
      -H 'Content-Type: application/json' -H "Origin: http://127.0.0.1:${PORT}" \
      -d '{"username":"admin","password":"TestPass123456!"}' -o /dev/null
    curl -s -b "$WORK/cookies.txt" -X POST "http://127.0.0.1:${PORT}/api/setup/admin" \
      -H 'Content-Type: application/json' -H "Origin: http://127.0.0.1:${PORT}" \
      -d '{"username":"admin","password":"TestPass123456!","password_confirm":"TestPass123456!"}' -o /dev/null
    curl -s -c "$WORK/cookies.txt" -X POST "http://127.0.0.1:${PORT}/api/auth/login" \
      -H 'Content-Type: application/json' -H "Origin: http://127.0.0.1:${PORT}" \
      -d '{"username":"admin","password":"TestPass123456!"}' -o /dev/null
    UC=$(curl -s -b "$WORK/cookies.txt" -X POST "http://127.0.0.1:${PORT}/api/admin/site-assets" \
      -H "Origin: http://127.0.0.1:${PORT}" -F "file=@$WORK/test5m.png;type=image/png" \
      -o /dev/null -w '%{http_code}')
    echo "    4 MiB 上传: HTTP $UC，HWM $(grep VmHWM /proc/$PID/status | awk '{print $2}') kB"
  fi

  if [ -n "${CG:-}" ] && [ -d "/sys/fs/cgroup$CG" ]; then
    PEAK=$(cat "/sys/fs/cgroup$CG/memory.peak" 2>/dev/null)
    echo "    cgroup 峰值: $((PEAK/1024/1024)) MB / ${LIMIT_MB} MB"
  fi
else
  red "  上限 ${LIMIT_MB}MB => 健康检查 $CODE (失败)"
  tail -3 "$WORK/limit.log"
fi
