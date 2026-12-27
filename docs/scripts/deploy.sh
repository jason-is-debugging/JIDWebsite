#!/usr/bin/env bash
# 完整部署 —— JID Website（前端 + 后端 + nginx）
#
# 一次性把整个项目部署到云服务器：
#   - 后端：musl 静态交叉编译产物（本地编，服务器不需要装 Rust）
#   - 前端：Vite 构建产物（静态文件，服务器不需要 Node）
#   - nginx：静态托管 + API 反代
#
# 用法：./deploy.sh <server> <host> [app-origin]
# 例：  ./deploy.sh 8.134.215.23 8.134.215.23 http://8.134.215.23

set -euo pipefail

SERVER="${1:?用法: deploy.sh <server> <host> [app-origin]}"
HOST_VAL="${2:?用法: deploy.sh <server> <host> [app-origin]}"
APP_ORIGIN="${3:-http://${HOST_VAL}}"

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
REMOTE=/opt/jid
ASKPASS="$HOME/.cache/jid-ssh/askpass.sh"
SSH_OPTS=(-o StrictHostKeyChecking=accept-new -o ConnectTimeout=20)

log() { printf '\n\033[1;34m==> %s\033[0m\n' "$*"; }
ok()  { printf '\033[1;32m  ✓ %s\033[0m\n' "$*"; }
die() { printf '\033[1;31m  ✗ %s\033[0m\n' "$*" >&2; exit 1; }

ssh_r() {
  SSH_ASKPASS="$ASKPASS" SSH_ASKPASS_REQUIRE=force DISPLAY=:0 \
    setsid -w ssh "${SSH_OPTS[@]}" "root@${SERVER}" "$@"
}
rsync_r() {
  SSH_ASKPASS="$ASKPASS" SSH_ASKPASS_REQUIRE=force DISPLAY=:0 \
    setsid -w rsync -az -e "ssh ${SSH_OPTS[*]}" "$@"
}

[ -x "$ASKPASS" ] || die "缺少 askpass：$ASKPASS"

# ---------------------------------------------------------------------------
log "1/8 服务器环境"
# ---------------------------------------------------------------------------
ssh_r "set -e
  apt-get update -qq
  apt-get install -y -qq nginx rsync
  mkdir -p ${REMOTE}/{bin,dist,data,storage/site,storage/drive,logs}
  id -u jid >/dev/null 2>&1 || useradd -r -s /usr/sbin/nologin -d ${REMOTE} jid
  chown -R jid:jid ${REMOTE}
  # nginx 要能穿越 /opt/jid 读 dist，但不能列目录（711 而非 755）
  chmod 711 ${REMOTE}
  chmod 755 ${REMOTE}/dist
  echo '  ✓ 环境就绪'
"

# ---------------------------------------------------------------------------
log "2/8 交叉编译后端（musl 静态）"
# ---------------------------------------------------------------------------
# ⚠️ 复用 build-musl.sh，**不要在这里另写一套 cargo build**。
#
# 之前这里是复制粘贴的，结果两边漂移了：deploy.sh 少设了
# CC_x86_64_unknown_linux_musl / CXX_... / AR_... 这三个环境变量，
# cc-rs 找不到 x86_64-linux-musl-gcc 就报
# 「failed to find tool "x86_64-linux-musl-gcc"」。
# 之所以一直没暴露，是因为 Cargo 复用了 build-musl.sh 编出的旧产物，
# 源码一改要重编，漂移就显形了。
#
# 交叉编译的**全部**环境变量与参数都收敛在 build-musl.sh 一处。
"$ROOT/docs/scripts/build-musl.sh"

export CARGO_TARGET_DIR="$ROOT/backend/target-musl"
BIN="$CARGO_TARGET_DIR/x86_64-unknown-linux-musl/release/jid-backend"
RESET_BIN="$CARGO_TARGET_DIR/x86_64-unknown-linux-musl/release/reset-admin"
INSPECT_BIN="$CARGO_TARGET_DIR/x86_64-unknown-linux-musl/release/jid-inspect"
[ -f "$BIN" ] || die "编译产物不存在"
[ -f "$RESET_BIN" ] || die "reset-admin 编译产物不存在"
[ -f "$INSPECT_BIN" ] || die "jid-inspect 编译产物不存在"

# ⚠️ 静态链接的判据是「**没有 NEEDED 条目**」，不是 file 输出里的 static-pie。
#    static-pie 说的是「静态链接的 PIE 可执行文件」——
#    zig-cc 这条链产出的是普通静态 ELF，不是 PIE，
#    用 static-pie 去 grep 会误判成「不是静态链接产物」。
#
#    真正要确认的是：产物不依赖目标机上任何 .so。
if readelf -d "$BIN" 2>&1 | grep -qi "NEEDED"; then
  die "仍有动态依赖，产物不能在目标机直接跑：$(readelf -d "$BIN" | grep -i NEEDED)"
fi
file "$BIN" | grep -q "statically linked" || die "不是静态链接产物：$(file "$BIN")"
ok "后端编译完成（静态链接，无动态依赖）"

# ---------------------------------------------------------------------------
log "3/8 构建前端"
# ---------------------------------------------------------------------------
cd "$ROOT/frontend"
pnpm run build
[ -f dist/index.html ] || die "前端构建失败"
ok "前端构建完成"

# ---------------------------------------------------------------------------
log "4/8 上传产物"
# ---------------------------------------------------------------------------
rsync_r "$BIN" "root@${SERVER}:${REMOTE}/bin/jid-backend"
# reset-admin 必须无条件同步 —— 它带自己的迁移版本，
# 旧版本对着已升级的库会报「migration was previously applied but is missing」
rsync_r "$RESET_BIN" "root@${SERVER}:${REMOTE}/bin/reset-admin"
rsync_r "$INSPECT_BIN" "root@${SERVER}:${REMOTE}/bin/jid-inspect"
rsync_r --delete "$ROOT/frontend/dist/" "root@${SERVER}:${REMOTE}/dist/"
ok "产物已上传"

# ---------------------------------------------------------------------------
log "5/8 环境变量"
# ---------------------------------------------------------------------------
ssh_r "set -e
  cat > ${REMOTE}/.env <<EOF
DATABASE_URL=sqlite://${REMOTE}/data/jid.db
APP_HOST=127.0.0.1
APP_PORT=3000
APP_ORIGIN=${APP_ORIGIN}
STATIC_DIR=${REMOTE}/dist
STORAGE_DIR=${REMOTE}/storage
SESSION_TTL_SECONDS=604800
LOG_LEVEL=info
RUST_LOG=jid_backend=info
EOF
  chown jid:jid ${REMOTE}/.env && chmod 600 ${REMOTE}/.env
  chown -R jid:jid ${REMOTE}/bin ${REMOTE}/dist
  echo '  ✓ .env 已写入'
"

# ---------------------------------------------------------------------------
log "6/8 systemd 服务"
# ---------------------------------------------------------------------------
ssh_r "set -e
  cat > /etc/systemd/system/jid.service <<EOF
[Unit]
Description=JID Website Backend
After=network.target

[Service]
Type=simple
User=jid
Group=jid
WorkingDirectory=${REMOTE}
EnvironmentFile=${REMOTE}/.env
ExecStart=${REMOTE}/bin/jid-backend
Restart=on-failure
RestartSec=3
MemoryMax=256M
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ReadWritePaths=${REMOTE}/data ${REMOTE}/storage ${REMOTE}/logs

[Install]
WantedBy=multi-user.target
EOF
  systemctl daemon-reload
  systemctl enable jid
  systemctl restart jid
  sleep 3
  systemctl is-active jid
"

# ---------------------------------------------------------------------------
log "7/8 nginx"
# ---------------------------------------------------------------------------
ssh_r "set -e
  cat > /etc/nginx/sites-available/jid <<'EOF'
server {
    listen 80;
    server_name ${HOST_VAL};
    root ${REMOTE}/dist;
    index index.html;

    client_max_body_size 8m;

    location /assets/ {
        expires 1y;
        add_header Cache-Control \"public, immutable\";
    }

    # API 反代 —— 必须保留 Origin/Referer（后端 CSRF 校验依赖这两个头）
    location /api/ {
        proxy_pass http://127.0.0.1:3000;
        proxy_set_header Host \$host;
        proxy_set_header X-Real-IP \$remote_addr;
        proxy_set_header X-Forwarded-For \$proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto \$scheme;
    }

    # 后端直接生成的 SEO 文件，不能被 SPA 回退吞掉
    location = /sitemap.xml {
        proxy_pass http://127.0.0.1:3000;
        proxy_set_header Host \$host;
        proxy_set_header X-Real-IP \$remote_addr;
        proxy_set_header X-Forwarded-For \$proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto \$scheme;
    }

    location = /robots.txt {
        proxy_pass http://127.0.0.1:3000;
        proxy_set_header Host \$host;
        proxy_set_header X-Real-IP \$remote_addr;
        proxy_set_header X-Forwarded-For \$proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto \$scheme;
    }

    location / {
        try_files \$uri \$uri/ /index.html;
    }
}
EOF
  ln -sf /etc/nginx/sites-available/jid /etc/nginx/sites-enabled/jid
  rm -f /etc/nginx/sites-enabled/default
  nginx -t
  systemctl reload nginx
  systemctl enable nginx
"

# ---------------------------------------------------------------------------
log "8/8 验证"
# ---------------------------------------------------------------------------
ssh_r "set -e
  echo '--- 服务状态 ---'
  systemctl --no-pager status jid | head -5
  echo
  echo '--- 健康检查 ---'
  curl -sS http://127.0.0.1:3000/api/health
  echo
  echo '--- 初始化状态 ---'
  curl -sS http://127.0.0.1:3000/api/setup/status
  echo
  echo '--- 经 nginx 首页 ---'
  curl -sS -o /dev/null -w 'HTTP %{http_code}  %{size_download} B\n' http://127.0.0.1/
  echo '--- SPA 回退 ---'
  curl -sS -o /dev/null -w 'HTTP %{http_code}\n' http://127.0.0.1/admin/login
  echo '--- 内存 ---'
  PID=\$(pgrep -f jid-backend | head -1)
  grep -E 'VmRSS|VmHWM' /proc/\$PID/status
  echo '--- 错误日志 ---'
  journalctl -u jid -p err --no-pager | tail -3
"

log "部署完成"
echo
echo "  前台   ${APP_ORIGIN}/"
echo "  后台   ${APP_ORIGIN}/admin/login"
echo "  初始化 ${APP_ORIGIN}/admin/setup   （仅首次，数据库已有管理员则不可用）"
echo
echo "  看日志： ssh root@${SERVER} 'journalctl -u jid -f'"
