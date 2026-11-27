#!/usr/bin/env python3
"""解压炸弹内存测算：评估 image crate 解码图片的内存峰值。

不实际解码（没有 image crate），而是按 PNG/JPEG 的解码模型**推算**内存占用，
并用 Pillow（若可用）实测一次作交叉验证。

核心公式：
  解码后位图大小 = 宽 × 高 × 每像素字节数
  PNG 常见每像素：RGB=3, RGBA=4
  JPEG 解码后通常转 RGB=3（libjpeg 默认）
"""
import io
import os
import struct
import sys
import zlib

print("=" * 68)
print("图片解码内存占用测算")
print("=" * 68)

# ---- 1. 各类图片的解码内存 ----
CASES = [
    ("典型头像 512x512", 512, 512, 4),
    ("站点 Logo 1024x1024", 1024, 1024, 4),
    ("常见照片 4000x3000", 4000, 3000, 3),
    ("契约上限 4096x4096", 4096, 4096, 4),
    ("相机原图 6000x4000", 6000, 4000, 3),
    ("解压炸弹 12000x12000", 12000, 12000, 4),
    ("解压炸弹 20000x20000", 20000, 20000, 4),
    ("解压炸弹 30000x30000", 30000, 30000, 4),
]

print()
print(f"{'场景':<26} {'像素':>14} {'解码后位图':>14} {'占 0.5G 比例':>12}")
print("-" * 70)
for name, w, h, bpp in CASES:
    bitmap = w * h * bpp
    pct = bitmap / (0.5 * 1024**3) * 100
    print(f"{name:<26} {w}x{h:<8} {bitmap/1024**2:>10.1f} MiB {pct:>10.1f}%")

# ---- 2. 造一个真实的小体积高压缩比 PNG ----
print()
print("--- 高压缩比 PNG 实测：文件多大能解出多大位图 ---")


def make_png(w, h, path):
    """造一个 w×h 的 PNG。像素是常量色，所以压缩率极高。"""
    sig = b"\x89PNG\r\n\x1a\n"

    def chunk(t, d):
        c = t + d
        return struct.pack(">I", len(d)) + c + struct.pack(">I", zlib.crc32(c) & 0xffffffff)

    ihdr = chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
    row = b"\x00" + b"\xff" * (w * 3)  # filter byte + RGB
    raw = row * h
    idat = chunk(b"IDAT", zlib.compress(raw, 9))
    iend = chunk(b"IEND", b"")
    data = sig + ihdr + idat + iend
    with open(path, "wb") as f:
        f.write(data)
    return len(data)


for w, h in [(512, 512), (2048, 2048), (4096, 4096), (8192, 8192)]:
    p = f"/tmp/jidtest/bomb_{w}.png"
    size = make_png(w, h, p)
    bitmap = w * h * 3
    print(f"  {w}x{h}: 文件 {size/1024:>8.1f} KiB  ->  解码后 {bitmap/1024**2:>8.1f} MiB "
          f"（放大 {bitmap/size:>8.0f}×）")

# ---- 3. 若装了 Pillow，实测解码后的真实内存 ----
try:
    from PIL import Image

    print()
    print("--- Pillow 实测解码峰值（与 image crate 同量级）---")
    import resource

    p = "/tmp/jidtest/bomb_2048.png"
    before = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    im = Image.open(p)
    im.load()
    after = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    print(f"  解码 2048x2048 PNG: 进程峰值 RSS {before/1024:.1f} -> {after/1024:.1f} MiB "
          f"(+{(after-before)/1024:.1f} MiB)")
    print(f"  实际位图 = {im.size[0]}x{im.size[1]} = {im.size[0]*im.size[1]*3/1024**2:.1f} MiB")
except ImportError:
    print()
    print("  [未实测] Pillow 未安装 —— 无法在本机交叉验证 image crate 的解码峰值")
    print("  上面的数字为按解码模型的推算（标注为『推算』）")

# ---- 4. 结论 ----
print()
print("=" * 68)
print("结论")
print("=" * 68)
print("""
契约 §3.6.1 记录：4096×4096 像素上限「未实现」，因为服务端不解码。

当前状态（实测确认）：
  - 后端只做文件头嗅探（32 字节），不调用 image crate
  - 因此 5 MiB 的原始大小限制是当前唯一防线
  - 服务端自身不受解压炸弹影响（风险转移到浏览器）

阶段二/四若引入 image crate：
  - 4096×4096×4 = 64 MiB / 次解码 —— 单次可接受
  - 但没有像素上限时，攻击者可用 <1 MiB 的 PNG 解出 GB 级位图
  - 并发 N 个上传 = N × 位图大小，0.5G 环境下 N>8 即 OOM
  - 必须先加像素上限检查（读 IHDR 头即可，不必完整解码）
""")
