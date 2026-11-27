#!/usr/bin/env bash
# Postgres 内存占用测量脚本。
#
# 对比三种配置：
#   A. 默认配置（initdb 生成：shared_buffers=128MB, max_connections=100）
#   B. 低配配置（shared_buffers=32MB, max_connections=20, work_mem=1MB）
#   C. 极限配置（shared_buffers=16MB, max_connections=10, work_mem=512kB）
#
# 每种配置测：空闲内存 / 灌 10 万行后内存 / checkpoint 后内存 / 20 并发查询后内存。

set -uo pipefail
PGBIN="${PGBIN:-/tmp/pgprefix/bin}"
PGDATA="${PGDATA:-/tmp/pgdata}"
DB="jiddb"

blue() { printf '\033[34m%s\033[0m\n' "$*"; }

pg_total_mb() {
  ps -eo rss,comm | awk '/postgres/{s+=$1} END {printf "%.1f", s/1024}'
}

pg_detail() {
  ps -eo pid,rss,comm --sort=-rss | grep postgres | head -7 | \
    awk '{printf "    pid=%s rss=%.1fMB %s\n", $1, $2/1024, $3}'
}

apply_config() {
  local sb=$1 mc=$2 wm=$3 mwm=$4
  cat >> "$PGDATA/postgresql.conf" <<EOF

# ---- 低配测量配置 ----
shared_buffers = $sb
max_connections = $mc
work_mem = $wm
maintenance_work_mem = $mwm
effective_cache_size = 64MB
EOF
}

restart_pg() {
  "$PGBIN/pg_ctl" -D "$PGDATA" -m fast stop > /dev/null 2>&1
  sleep 2
  setsid nohup "$PGBIN/pg_ctl" -D "$PGDATA" -l "$PGDATA/server.log" start > /dev/null 2>&1 < /dev/null &
  sleep 5
}

measure() {
  local label=$1
  echo
  blue "--- $label ---"
  printf "  空闲合计        : %s MB\n" "$(pg_total_mb)"
  pg_detail
  # 灌数据
  "$PGBIN/psql" -U jid -d "$DB" -q -c "TRUNCATE t;" > /dev/null 2>&1
  "$PGBIN/psql" -U jid -d "$DB" -q -c \
    "INSERT INTO t(name, body) SELECT 'name-'||g, repeat('lorem ipsum dolor sit amet ', 20) FROM generate_series(1,100000) g;" > /dev/null 2>&1
  printf "  灌 10 万行后   : %s MB\n" "$(pg_total_mb)"
  "$PGBIN/psql" -U jid -d postgres -c "CHECKPOINT;" > /dev/null 2>&1
  sleep 2
  printf "  checkpoint 后   : %s MB\n" "$(pg_total_mb)"
  # 并发查询
  for i in $(seq 1 20); do
    ("$PGBIN/psql" -U jid -d "$DB" -t -c "SELECT count(*) FROM t WHERE name LIKE '%name-5%';" > /dev/null 2>&1) &
  done
  wait
  sleep 1
  printf "  20 并发查询后  : %s MB\n" "$(pg_total_mb)"
  pg_detail
}

blue "=============================================="
blue "Postgres 内存占用测量"
blue "=============================================="

echo "initdb 默认配置值："
grep -E "^(shared_buffers|max_connections|work_mem|maintenance_work_mem)" "$PGDATA/postgresql.conf"

# --- A. 默认配置 ---
measure "A. 默认配置 (shared_buffers=128MB, max_connections=100)"

# --- B. 低配配置 ---
# 改配置需要重启；清掉之前追加的内容避免重复
python3 - "$PGDATA/postgresql.conf" <<'PY'
import sys, re
p = sys.argv[1]
s = open(p).read()
s = s.split('# ---- 低配测量配置 ----')[0]
open(p,'w').write(s)
PY
apply_config "32MB" "20" "1MB" "16MB"
restart_pg
measure "B. 低配配置 (shared_buffers=32MB, max_connections=20, work_mem=1MB)"

# --- C. 极限配置 ---
python3 - "$PGDATA/postgresql.conf" <<'PY'
import sys
p = sys.argv[1]
s = open(p).read().split('# ---- 低配测量配置 ----')[0]
open(p,'w').write(s)
PY
apply_config "16MB" "10" "512kB" "8MB"
restart_pg
measure "C. 极限配置 (shared_buffers=16MB, max_connections=10, work_mem=512kB)"

echo
blue "done"
