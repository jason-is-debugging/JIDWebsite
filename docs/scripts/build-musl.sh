#!/usr/bin/env bash
# musl 静态交叉编译 —— JID Website 后端
#
# 目标：本地交叉编译出 x86_64-unknown-linux-musl 静态二进制，
#      直接扔到 glibc 的 Debian 服务器上跑，不依赖目标机装任何东西。
#
# 背景：本地 Arch glibc 2.44 ≠ 服务器 Debian glibc 2.36，
#      动态链接的二进制不能直接部署。musl 静态链接绕开这个限制。
#
# 依赖（已装）：
#   ~/.cargo/bin/{rustup,cargo}   —— rustup，minimal profile
#   ~/zig/                        —— zig 0.13.0，作 C 编译器与链接器
#   docs/scripts/zig-cc           —— wrapper，滤掉 cc-rs 传的 GNU 风格 --target
#
# 用法：./build-musl.sh

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BACKEND="$ROOT/backend"
SCRIPTS="$ROOT/docs/scripts"

export CARGO_HOME="${CARGO_HOME:-$ROOT/.cargo-home}"
export CARGO_TARGET_DIR="$BACKEND/target-musl"
export PATH="$CARGO_HOME/bin:$HOME/zig:$PATH"

# zig 作 C 编译器与链接器
export ZIG_TARGET=x86_64-linux-musl
export CC_x86_64_unknown_linux_musl="$SCRIPTS/zig-cc"
export CXX_x86_64_unknown_linux_musl="$SCRIPTS/zig-cxx"
export AR_x86_64_unknown_linux_musl="zig ar"

log() { printf '\n\033[1;34m==> %s\033[0m\n' "$*"; }

# ---------------------------------------------------------------------------
log "检查工具链"
# ---------------------------------------------------------------------------
command -v cargo  >/dev/null || { echo "缺 cargo"; exit 1; }
command -v zig    >/dev/null || { echo "缺 zig"; exit 1; }
[ -x "$SCRIPTS/zig-cc" ] || { echo "缺 $SCRIPTS/zig-cc wrapper"; exit 1; }
rustup target list --installed | grep -q x86_64-unknown-linux-musl \
  || { echo "缺 musl target，先跑: rustup target add x86_64-unknown-linux-musl"; exit 1; }
echo "  ✓ 工具链就绪"

# ---------------------------------------------------------------------------
log "交叉编译（release, musl 静态）"
# ---------------------------------------------------------------------------
cd "$BACKEND"
cargo build --release \
  --target x86_64-unknown-linux-musl \
  --config "target.x86_64-unknown-linux-musl.linker=\"$SCRIPTS/zig-cc\""

BIN="$CARGO_TARGET_DIR/x86_64-unknown-linux-musl/release/jid-backend"
[ -f "$BIN" ] || { echo "产物不存在：$BIN"; exit 1; }

# ---------------------------------------------------------------------------
log "验证静态链接"
# ---------------------------------------------------------------------------
echo "--- 产物大小 ---"
ls -lh "$BIN"

echo "--- 动态依赖（应只有 libc/ld-musl，无 libsqlite3）---"
ldd "$BIN" 2>&1 || true

echo "--- 是否静态链接了 sqlite ---"
if ldd "$BIN" 2>&1 | grep -qi sqlite; then
  echo "  ✗ 仍动态链接 sqlite，产物不自包含"
  exit 1
else
  echo "  ✓ sqlite 已静态编入，产物自包含"
fi

# ---------------------------------------------------------------------------
log "产物就绪"
# ---------------------------------------------------------------------------
echo "$BIN"
