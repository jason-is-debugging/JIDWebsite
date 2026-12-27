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

# ⚠️ RUSTUP_HOME 必须显式指向真实 toolchain 所在处 ——
#    .cargo-home/bin/ 里的 cargo/rustc 都是指向 rustup 的软链，
#    而 toolchain 装在 ~/.rustup 下。
#    不设这个变量时 rustup 会找不到 toolchain，
#    报「could not choose a version of rustup to run」，
#    musl target 也就用不上（脚本的检查会直接退出）。
export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"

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
# 两个 --config 缺一不可：
#
# - `link-self-contained=no`：不让 rustc 塞自己那套 musl sysroot 的
#   crt 对象与 libc.a。rustc 自带的 musl 版本较老，缺 `pread64`/`lstat64`
#   等 SQLite 需要的符号；改由 zig 提供整套 musl。
# - `target-feature=+crt-static`：走静态链接路径，产出不依赖任何 .so。
#
# zig-cc wrapper 会把 target 固定成 musl（见 wrapper 注释），所以最终产物
# 是纯 musl 静态二进制，扔到 glibc 的 Debian 上也能跑。
cargo build --release \
  --target x86_64-unknown-linux-musl \
  --bin jid-backend --bin reset-admin --bin jid-inspect \
  --config "target.x86_64-unknown-linux-musl.linker=\"$SCRIPTS/zig-cc\"" \
  --config "target.x86_64-unknown-linux-musl.rustflags=[\"-C\",\"link-self-contained=no\",\"-C\",\"target-feature=+crt-static\"]"

BIN="$CARGO_TARGET_DIR/x86_64-unknown-linux-musl/release/jid-backend"
RESET_BIN="$CARGO_TARGET_DIR/x86_64-unknown-linux-musl/release/reset-admin"
[ -f "$BIN" ] || { echo "产物不存在：$BIN"; exit 1; }
# ⚠️ reset-admin 必须与 jid-backend 同版本 ——
#    旧工具对着已升级的库会报「migration was previously applied but is missing」。
[ -f "$RESET_BIN" ] || { echo "产物不存在：$RESET_BIN"; exit 1; }

# ---------------------------------------------------------------------------
log "验证静态链接"
# ---------------------------------------------------------------------------
echo "--- 产物大小 ---"
ls -lh "$BIN"

echo "--- file 类型（应为 statically linked）---"
file "$BIN"

echo "--- 动态依赖（应为空：not a dynamic executable）---"
ldd "$BIN" 2>&1 || true

echo "--- 是否残留动态依赖 ---"
if readelf -d "$BIN" 2>&1 | grep -qi "NEEDED"; then
  echo "  ✗ 仍有动态依赖，产物不能在目标机直接跑"
  readelf -d "$BIN" 2>&1 | grep -i "NEEDED"
  exit 1
else
  echo "  ✓ 无 NEEDED 条目，产物完全静态"
fi

echo "--- 是否静态链接了 sqlite ---"
# 注意：不能用 `strings | grep -q` —— pipefail 下 grep -q 提前退出会让
# strings 收到 SIGPIPE，整个管道的退出码变成非 0，误判为"没编进去"。
if [ "$(strings "$BIN" 2>/dev/null | grep -c 'SQLite format 3')" -gt 0 ]; then
  echo "  ✓ sqlite 已静态编入，产物自包含"
else
  echo "  ✗ 未找到 sqlite 特征字符串，sqlite 可能没编进去"
  exit 1
fi

# ---------------------------------------------------------------------------
log "产物就绪"
# ---------------------------------------------------------------------------
echo "$BIN"
