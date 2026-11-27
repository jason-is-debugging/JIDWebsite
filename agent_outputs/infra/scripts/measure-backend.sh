#!/usr/bin/env bash
# 后端资源占用测量脚本。
#
# 用法：先启动后端（见脚本顶部说明），再跑本脚本。
# 输出：二进制大小、空闲 RSS / VmHWM、空闲 CPU、上传峰值、并发峰值。
#
# 依赖：curl、python3（用于生成测试文件与并发压测）。不需要 ab/wrk。

set -uo pipefail

BASE="http://127.0.0.1:8787"
ORIGIN="http://127.0.0.1:8787"
WORK="${WORK:-/tmp/jidtest}"
JAR="$WORK/cookies.txt"

red()   { printf '\033[31m%s\033[0m\n' "$*"; }
green() { printf '\033[32m%s\033[0m\n' "$*"; }
blue()  { printf '\033[34m%s\033[0m\n' "$*"; }

hdr() {
  echo
  blue "=============================================="
  blue "$*"
  blue "=============================================="
}

pid_of() { pgrep -f 'jid-backend-release' | head -1; }

# 读 /proc/<pid>/status 里的 VmRSS / VmHWM（单位 kB）
rss_kb()  { grep -E '^VmRSS:'  /proc/$1/status | awk '{print $2}'; }
hwm_kb()  { grep -E '^VmHWM:'  /proc/$1/status | awk '{print $2}'; }
threads() { grep -E '^Threads:' /proc/$1/status | awk '{print $2}'; }

# 采样 CPU：累计 utime+stime（tick），100 tick = 1 秒 CPU 时间
cpu_ticks() { awk '{print $14+$15}' /proc/$1/stat; }

report_mem() {
  local pid=$1 label=$2
  echo "  [$label] RSS=$(rss_kb "$pid") kB  VmHWM=$(hwm_kb "$pid") kB  threads=$(threads "$pid")"
}

# ---------------------------------------------------------------- 二进制
hdr "1. 构建产物"
BIN="${BIN:-$WORK/jid-backend-release}"
if [ -f "$BIN" ]; then
  printf "  jid-backend   : %s bytes\n" "$(stat -c%s "$BIN")"
else
  red "  未找到二进制 $BIN"
fi
printf "  reset-admin   : %s bytes\n" "$(stat -c%s "${BIN%/jid-backend-release}/reset-admin-release" 2>/dev/null || echo n/a)"

# ---------------------------------------------------------------- 启动
hdr "2. 启动与空闲资源"
PID=$(pid_of)
if [ -z "$PID" ]; then
  red "  后端未运行，先启动："
  echo "  DATABASE_URL=sqlite:////tmp/jidtest/test.db APP_ORIGIN=$ORIGIN APP_HOST=127.0.0.1 APP_PORT=8787 \\"
  echo "  STATIC_DIR=<repo>/frontend/dist STORAGE_DIR=$WORK/storage DATABASE_MAX_CONNECTIONS=10 \\"
  echo "  $BIN"
  exit 1
fi
echo "  PID=$PID"
report_mem "$PID" "启动后立即"

# 初始化管理员（需要 password_confirm）
curl -s -o /dev/null -X POST "$BASE/api/setup/admin" \
  -H 'Content-Type: application/json' -H "Origin: $ORIGIN" \
  -d '{"username":"admin","password":"TestPass123456!","password_confirm":"TestPass123456!"}'

sleep 2
report_mem "$PID" "空闲 2s 后"

T0=$(cpu_ticks "$PID"); sleep 5; T1=$(cpu_ticks "$PID")
echo "  空闲 5s CPU 时间: $((T1-T0)) tick  (100 tick = 1 core-second) => $(( (T1-T0)*2 / 10 ))% of one core"

# ---------------------------------------------------------------- 上传峰值
hdr "3. 文件上传 —— 流式验证"
# 造一个 ~5 MiB 的合法 PNG（PNG 头合法即可通过服务端嗅探）
python3 - "$WORK/test5m.png" <<'PY'
import sys, struct, zlib, os, random
path = sys.argv[1]
target = 4 * 1024 * 1024  # 留出余量，确保不超过服务端 5 MiB 上限
sig = b'\x89PNG\r\n\x1a\n'
def chunk(t, d):
    c = t + d
    return struct.pack('>I', len(d)) + c + struct.pack('>I', zlib.crc32(c) & 0xffffffff)
ihdr = chunk(b'IHDR', struct.pack('>IIBBBBB', 1, 1, 8, 2, 0, 0, 0))
# 用不可压缩的伪随机数据撑体积（压缩后仍接近原大小）
random.seed(42)
raw = bytes(random.getrandbits(8) for _ in range(target))
idat = chunk(b'IDAT', zlib.compress(raw, 0))
iend = chunk(b'IEND', b'')
open(path,'wb').write(sig + ihdr + idat + iend)
print(f"  造的 PNG: {os.path.getsize(path)} bytes")
PY

# 登录拿 cookie
curl -s -c "$JAR" -X POST "$BASE/api/auth/login" \
  -H 'Content-Type: application/json' -H "Origin: $ORIGIN" \
  -d '{"username":"admin","password":"TestPass123456!"}' -o /dev/null

# 发布一份站点配置，让 /api/site-config 返回 200 而不是 404
curl -s -b "$JAR" -X PUT "$BASE/api/admin/site-config" \
  -H 'Content-Type: application/json' -H "Origin: $ORIGIN" \
  -d '{"site_name":"My Site","slogan":"hi","seo_description":"d","footer_copyright":"f","about_md":"# hi","email":"a@b.c","social_links":[],"home":{"show_blog":true,"show_drive":true,"blog_count":5,"drive_count":5}}' -o /dev/null -w "  保存 draft HTTP %{http_code}\n"
curl -s -b "$JAR" -X POST "$BASE/api/admin/site-config/publish" \
  -H "Origin: $ORIGIN" -o /dev/null -w "  publish HTTP %{http_code}\n"
echo "  site-config 现返回: $(curl -s -o /dev/null -w '%{http_code}' $BASE/api/site-config)"

BEFORE_HWM=$(hwm_kb "$PID")
echo "  上传前 VmHWM=$BEFORE_HWM kB"
curl -s -b "$JAR" -X POST "$BASE/api/admin/site-assets" \
  -H "Origin: $ORIGIN" -F "file=@$WORK/test5m.png;type=image/png" \
  -w "\n  HTTP %{http_code}  上传耗时 %{time_total}s\n" -o /tmp/jidtest/upload_resp.json
cat /tmp/jidtest/upload_resp.json | head -c 300; echo
sleep 1
AFTER_HWM=$(hwm_kb "$PID")
echo "  上传后 VmHWM=$AFTER_HWM kB  (峰值增量: $((AFTER_HWM-BEFORE_HWM)) kB)"
report_mem "$PID" "上传后"

# 再传一次，确认峰值不随次数累积
curl -s -b "$JAR" -X POST "$BASE/api/admin/site-assets" \
  -H "Origin: $ORIGIN" -F "file=@$WORK/test5m.png;type=image/png" -o /dev/null
sleep 1
report_mem "$PID" "第二次上传后"

# ---------------------------------------------------------------- 并发
hdr "4. 并发请求峰值"
for C in 50 100 500; do
  T0=$(cpu_ticks "$PID")
  python3 - "$BASE" "$C" <<'PY'
import sys, threading, urllib.request, time
base, conc = sys.argv[1], int(sys.argv[2])
errs = [0]; oks = [0]
lock = threading.Lock()
def hit(i):
    try:
        r = urllib.request.urlopen(base + "/api/site-config", timeout=15)
        r.read()
        with lock: oks[0] += 1
    except Exception as e:
        with lock: errs[0] += 1
ts = []
for i in range(conc):
    t = threading.Thread(target=hit, args=(i,)); t.start(); ts.append(t)
for t in ts: t.join()
print(f"  并发 {conc}: 成功 {oks[0]}  错误 {errs[0]}")
PY
  T1=$(cpu_ticks "$PID")
  echo "  并发 $C 期间 CPU: $((T1-T0)) tick ($(( (T1-T0)*2/10 ))% of one core)"
  report_mem "$PID" "并发 $C 后"
done

# ---------------------------------------------------------------- 汇总
hdr "5. 汇总"
report_mem "$PID" "最终"
echo "  VmHWM (进程生命周期峰值 RSS) = $(hwm_kb "$PID") kB"
echo "  Threads = $(threads "$PID")"
