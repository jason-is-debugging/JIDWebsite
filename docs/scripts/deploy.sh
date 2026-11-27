#!/usr/bin/env bash
# 远程部署脚本 —— JID Website
#
# 目标：2 核 1.6G 的 Debian 12 服务器
# 拓扑：nginx(:80/:443) → Rust 后端(:3000, 仅 127.0.0.1) → SQLite
#
# 用法：
#   ./deploy.sh <server> <domain-or-ip> [app-origin]
#
# 例：
#   ./deploy.sh 8.134.215.23 8.134.215.23 http://8.134.215.23
#   ./deploy.sh 8.134.215.23 jid.example.com https://jid.example.com

set -euo pipefail

SERVER="${1:?用法: deploy.sh <server> <host> [app-origin]}"
HOSTNAME_VAL="${2:?用法: deploy.sh <server> <host> [app-origin]}"
APP_ORIGIN="${3:-http://${HOSTNAME_VAL}}"

REMOTE_ROOT="/opt/jid"
REMOTE_SRC="${REMOTE_ROOT}/src/backend"
LOCAL_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

ASKPASS="$HOME/.cache/jid-ssh/askpass.sh"
SSH_OPTS=(-o StrictHostKeyChecking=accept-new -o ConnectTimeout=20)

log() { printf '\n\033[1;34m==> %s\033[0m\n' "$*"; }
ok()  { printf '\033[1;32m  ✓ %s\033[0m\n' "$*"; }
die() { printf '\033[1;31m  ✗ %s\033[0m\n' "$*" >&2; exit 1; }

# 通过 SSH_ASKPASS 传密码（不落在命令行历史里）
ssh_remote() {
  SSH_ASKPASS="$ASKPASS" SSH_ASKPASS_REQUIRE=force DISPLAY=:0 \
    setsid -w ssh "${SSH_OPTS[@]}" "root@${SERVER}" "$@"
}

# 用 rsync 传（走 ssh）
rsync_remote() {
  SSH_ASKPASS="$ASKPASS" SSH_ASKPASS_REQUIRE=force DISPLAY=:0 \
    setsid -w rsync -az -e "ssh ${SSH_OPTS[*]}" "$@"
}

[ -x "$ASKPASS" ] || die "缺少 askpass 脚本：$ASKPASS"
[ -d "$LOCAL_ROOT/backend" ] || die "找不到本地 backend 目录"

# ---------------------------------------------------------------------------
log "1/9 服务器初始化：目录、用户、依赖"
# ---------------------------------------------------------------------------
ssh_remote "set -e
  apt-get update -qq
  apt-get install -y -qq nginx curl ca-certificates build-essential pkg-config libsqlite3-dev
  mkdir -p ${REMOTE_ROOT}/{bin,dist,data,storage/site,logs}
  id -u jid >/dev/null 2>&1 || useradd -r -s /usr/sbin/nologin -d ${REMOTE_ROOT} jid
  chown -R jid:jid ${REMOTE_ROOT}
  echo '  ✓ 目录/用户/依赖就绪'
"

# ---------------------------------------------------------------------------
log "2/9 安装 Rust 工具链"
# ---------------------------------------------------------------------------
ssh_remote "set -e
  if ! command -v cargo >/dev/null 2>&1 && [ ! -d /root/.cargo ]; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
      | sh -s -- -y --profile minimal --default-toolchain stable
  fi
  . /root/.cargo/env
  echo \"  ✓ rustc \$(rustc --version)\"
"

# ---------------------------------------------------------------------------
log "3/9 上传后端源码"
# ---------------------------------------------------------------------------
rsync_remote --delete \
  --exclude target --exclude .env \
  "$LOCAL_ROOT/backend/" "root@${SERVER}:${REMOTE_SRC}/"
ok "源码已传输"

# ---------------------------------------------------------------------------
log "4/9 服务器编译后端（release）"
# ---------------------------------------------------------------------------
ssh_remote "set -e
  cd ${REMOTE_SRC}
  . /root/.cargo/env
  cargo build --release
  cp target/release/jid-backend ${REMOTE_ROOT}/bin/
  [ -f target/release/reset-admin ] && cp target/release/reset-admin ${REMOTE_ROOT}/bin/
  chown -R jid:jid ${REMOTE_ROOT}
  ls -lh ${REMOTE_ROOT}/bin/
"

# ---------------------------------------------------------------------------
log "5/9 构建前端并上传静态文件"
# ---------------------------------------------------------------------------
if [ -d "$LOCAL_ROOT/frontend/dist" ] || (cd "$LOCAL_ROOT/frontend" && pnpm build >/dev/null 2>&1); then
  rsync_remote --delete "$LOCAL_ROOT/frontend/dist/" "root@${SERVER}:${REMOTE_ROOT}/dist/"
  ok "前端静态文件已上传"
else
  die "前端构建失败或 dist 不存在"
fi

# ---------------------------------------------------------------------------
log "6/9 写环境变量"
# ---------------------------------------------------------------------------
ssh_remote "set -e
  cat > ${REMOTE_ROOT}/.env <<EOF
# 绝对路径的 SQLite 连接串必须是**三个**斜杠：sqlite:///opt/jid/data/jid.db
# 两个斜杠会被解析成相对路径（opt/jid/data/jid.db），数据库就建错地方了。
DATABASE_URL=sqlite://${REMOTE_ROOT}/data/jid.db
APP_HOST=127.0.0.1
APP_PORT=3000
APP_ORIGIN=${APP_ORIGIN}
STATIC_DIR=${REMOTE_ROOT}/dist
STORAGE_DIR=${REMOTE_ROOT}/storage
SESSION_TTL_SECONDS=604800
LOG_LEVEL=info
RUST_LOG=jid_backend=info
EOF
  chown jid:jid ${REMOTE_ROOT}/.env
  chmod 600 ${REMOTE_ROOT}/.env
  echo '  ✓ .env 已写入'
"

# ---------------------------------------------------------------------------
log "7/9 systemd 服务"
# ---------------------------------------------------------------------------
ssh_remote "set -e
  cat > /etc/systemd/system/jid.service <<'EOF'
[Unit]
Description=JID Website Backend
After=network.target

[Service]
Type=simple
User=jid
Group=jid
WorkingDirectory=${REMOTE_ROOT}
EnvironmentFile=${REMOTE_ROOT}/.env
ExecStart=${REMOTE_ROOT}/bin/jid-backend
Restart=on-failure
RestartSec=3
MemoryMax=256M
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ReadWritePaths=${REMOTE_ROOT}/data ${REMOTE_ROOT}/storage ${REMOTE_ROOT}/logs

[Install]
WantedBy=multi-user.target
EOF
  systemctl daemon-reload
  systemctl enable jid
  systemctl restart jid
  sleep 3
  systemctl --no-pager status jid | head -12
"

# ---------------------------------------------------------------------------
log "8/9 nginx 配置"
# ---------------------------------------------------------------------------
ssh_remote "set -e
  cat > /etc/nginx/sites-available/jid <<'EOF'
server {
    listen 80;
    server_name ${HOSTNAME_VAL};
    root ${REMOTE_ROOT}/dist;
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

    location / {
        try_files \$uri \$uri/ /index.html;
    }
}
EOF
  ln -sf /etc/nginx/sites-available/jid /etc/nginx/sites-enabled/jid
  rm -f /etc/nginx/sites-enabled/default
  nginx -t
  systemctl reload nginx
  echo '  ✓ nginx 已配置'
"

# ---------------------------------------------------------------------------
log "9/9 验证"
# ---------------------------------------------------------------------------
ssh_remote "set -e
  echo '--- 健康检查 ---'
  curl -sS http://127.0.0.1:3000/api/health || true
  echo
  echo '--- 初始化状态 ---'
  curl -sS http://127.0.0.1:3000/api/setup/status || true
  echo
  echo '--- CSRF 校验（无 Origin 应被拒 10004）---'
  curl -sS -X POST http://127.0.0.1:3000/api/auth/login \
    -H 'content-type: application/json' \
    -d '{\"username\":\"x\",\"password\":\"y\"}' || true
  echo
  echo '--- 前端 index.html ---'
  curl -sSI http://127.0.0.1/ | head -3
  echo
  echo '--- 内存占用 ---'
  PID=\$(pgrep -f jid-backend | head -1)
  if [ -n \"\$PID\" ]; then
    grep -E 'VmRSS|VmHWM' /proc/\$PID/status
  fi
  echo
  echo '--- 数据库文件 ---'
  ls -la ${REMOTE_ROOT}/data/ || true
"

log "部署完成"
echo
echo "站点地址： ${APP_ORIGIN}"
echo "后台入口： ${APP_ORIGIN}/admin/login"
echo "初始化：   ${APP_ORIGIN}/admin/setup   （仅首次，数据库中已有管理员则此页不可用）"
echo
echo "查看日志： ssh root@${SERVER} 'journalctl -u jid -f'"
