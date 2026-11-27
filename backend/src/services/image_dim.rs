//! 图片像素尺寸探测。
//!
//! 只读**文件头**里的尺寸字段，**不解码像素数据** —— 这是刻意的取舍：
//!
//! - 解码（`image` crate 之类）能拿到精确尺寸，但会把整个文件读进内存并展开像素，
//!   反而把"解压炸弹"的风险搬到服务端。
//! - 头部的尺寸字段是文件**自己声明**的宽高。服务端只拿它做**上限校验**，
//!   不拿它当可信数据 —— 上限校验的语义是"声明超过上限就拒"，
//!   声明得小但实际解码很大是浏览器侧的问题，不是服务端的。
//!
//! 四种格式的尺寸字段位置（均为大端除 GIF 外）：
//!
//! | 格式 | 位置 | 编码 |
//! | --- | --- | --- |
//! | PNG | IHDR 块内偏移 16~24 | u32 × 2 |
//! | GIF | 偏移 6~10 | u16 × 2（小端） |
//! | WebP | VP8 / VP8L / VP8X 头 | 变长 |
//! | JPEG | SOFn 段内 | u16 × 2 |

/// 探测结果。宽高是 `None` 表示**头里没读出来**（格式不认识或数据被截断）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dimensions {
    pub width: u32,
    pub height: u32,
}

/// 从图片头部探测像素宽高。
///
/// 只看前 `bytes.len()` 个字节 —— 读不出就返回 `None`，
/// 不猜、不用默认值。
pub fn probe(bytes: &[u8]) -> Option<Dimensions> {
    if bytes.len() >= 24 && bytes[..8] == PNG_MAGIC {
        return probe_png(bytes);
    }

    if bytes.len() >= 10 && (&bytes[..6] == b"GIF87a" || &bytes[..6] == b"GIF89a") {
        return probe_gif(bytes);
    }

    if bytes.len() >= 16 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return probe_webp(bytes);
    }

    if bytes.len() >= 4 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return probe_jpeg(bytes);
    }

    None
}

/// PNG 魔数。
const PNG_MAGIC: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

/// 探测 PNG 尺寸。
///
/// 结构：8 字节魔数 → 4 字节块长 → 4 字节 "IHDR" → 宽(4) → 高(4)。
/// 宽高是大端 u32。
fn probe_png(bytes: &[u8]) -> Option<Dimensions> {
    // 8 魔数 + 4 长度 + 4 "IHDR" + 4 宽 + 4 高 = 24
    if bytes.len() < 24 || &bytes[12..16] != b"IHDR" {
        return None;
    }

    Some(Dimensions {
        width: u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]),
        height: u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]),
    })
}

/// 探测 GIF 尺寸。
///
/// 结构：6 字节 "GIF89a" → 逻辑屏宽(2，小端) → 逻辑屏高(2，小端)。
fn probe_gif(bytes: &[u8]) -> Option<Dimensions> {
    if bytes.len() < 10 {
        return None;
    }

    Some(Dimensions {
        width: u16::from_le_bytes([bytes[6], bytes[7]]) as u32,
        height: u16::from_le_bytes([bytes[8], bytes[9]]) as u32,
    })
}

/// 探测 WebP 尺寸。
///
/// RIFF 容器里放的是三种位流之一，头部位置各不相同：
/// - `VP8 `（有损）：宽高各 14 位，藏在首个帧头里。
/// - `VP8L`（无损）：14 位宽 + 14 位高，打包在同一个 u32 里。
/// - `VP8X`（扩展）：24 位宽 + 24 位高，各 3 字节小端。
fn probe_webp(bytes: &[u8]) -> Option<Dimensions> {
    match &bytes[12..16] {
        b"VP8X" => {
            if bytes.len() < 30 {
                return None;
            }
            // 画布宽高在 VP8X 头的 24~30 字节（1 字节标志 + 3 字节小端）。
            Some(Dimensions {
                width: u32::from(bytes[24])
                    | (u32::from(bytes[25]) << 8)
                    | (u32::from(bytes[26]) << 16),
                height: u32::from(bytes[27])
                    | (u32::from(bytes[28]) << 8)
                    | (u32::from(bytes[29]) << 16),
            })
        }
        b"VP8L" => {
            if bytes.len() < 25 {
                return None;
            }
            // VP8L 帧头：1 字节签名 0x2F + 4 字节打包尺寸。
            // 打包方式：bits 0-13 = 宽 - 1，bits 14-27 = 高 - 1。
            let packed = u32::from_le_bytes([bytes[21], bytes[22], bytes[23], bytes[24]]);
            Some(Dimensions {
                width: (packed & 0x3FFF) + 1,
                height: ((packed >> 14) & 0x3FFF) + 1,
            })
        }
        b"VP8 " => {
            if bytes.len() < 30 {
                return None;
            }
            // 有损 VP8 帧头：3 字节帧标签 + 3 字节同步码 0x9D 0x01 0x2A，
            // 之后 2 字节宽（14 位）+ 2 字节高（14 位）。
            if bytes[23] != 0x9D || bytes[24] != 0x01 || bytes[25] != 0x2A {
                return None;
            }
            let width = u16::from_le_bytes([bytes[26], bytes[27]]) & 0x3FFF;
            let height = u16::from_le_bytes([bytes[28], bytes[29]]) & 0x3FFF;
            Some(Dimensions {
                width: width as u32,
                height: height as u32,
            })
        }
        _ => None,
    }
}

/// 探测 JPEG 尺寸。
///
/// JPEG 的尺寸在 SOF 段里，位置不定 —— 必须逐段扫描：
/// 标记以 `0xFF` 开头，段体有 2 字节长度（不含长度字段本身）。
/// 遇到 SOF0/1/2/3/5/6/7/9/10/11/13/14/15 时，段体开头就是宽高。
fn probe_jpeg(bytes: &[u8]) -> Option<Dimensions> {
    let mut pos = 2usize; // 跳过 SOI

    while pos + 4 <= bytes.len() {
        // 标记前可能有若干个 0xFF 填充字节。
        if bytes[pos] != 0xFF {
            pos += 1;
            continue;
        }

        let marker = bytes[pos + 1];

        // 填充字节：连续的 0xFF。
        if marker == 0xFF {
            pos += 1;
            continue;
        }

        // 无段体的标记：0xD0~0xD9（除 D8/D9）、0x01（TEM）。
        if (0xD0..=0xD9).contains(&marker) && marker != 0xD8 && marker != 0xD9 {
            pos += 2;
            continue;
        }

        // 到达段体长度字段。
        if pos + 4 > bytes.len() {
            return None;
        }

        let length = u16::from_be_bytes([bytes[pos + 2], bytes[pos + 3]]) as usize;

        if length < 2 {
            // 长度非法，继续扫描会死循环 —— 直接放弃。
            return None;
        }

        if is_sof_marker(marker) {
            // SOF 段体：1 字节精度 + 2 字节高 + 2 字节宽。
            if pos + 9 > bytes.len() {
                return None;
            }
            let height = u16::from_be_bytes([bytes[pos + 5], bytes[pos + 6]]) as u32;
            let width = u16::from_be_bytes([bytes[pos + 7], bytes[pos + 8]]) as u32;
            return Some(Dimensions { width, height });
        }

        // 跳过整个段。SOS（0xDA）之后是压缩数据，不再有尺寸信息。
        if marker == 0xDA {
            return None;
        }

        pos += 2 + length;
    }

    None
}

/// 判断是不是"帧起始"标记 —— 这类段里带尺寸。
///
/// 不含 SOF4 (0xC4)、SOF8 (0xC8)、SOF12 (0xCC) —— 它们不是帧起始标记。
fn is_sof_marker(marker: u8) -> bool {
    matches!(
        marker,
        0xC0 | 0xC1 | 0xC2 | 0xC3 | 0xC5 | 0xC6 | 0xC7 | 0xC9 | 0xCA | 0xCB | 0xCD | 0xCE
            | 0xCF
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 构造一个 PNG 头（IHDR 里带指定宽高）。
    fn png_header(width: u32, height: u32) -> Vec<u8> {
        let mut out = PNG_MAGIC.to_vec();
        out.extend_from_slice(&13u32.to_be_bytes());
        out.extend_from_slice(b"IHDR");
        out.extend_from_slice(&width.to_be_bytes());
        out.extend_from_slice(&height.to_be_bytes());
        out.extend_from_slice(&[8, 6, 0, 0, 0]); // 位深/颜色类型等
        out.extend_from_slice(&[0x1F, 0x15, 0xC4, 0x89]); // CRC 占位
        out
    }

    #[test]
    fn probes_png_dimensions() {
        let dims = probe(&png_header(512, 256)).expect("应当读出 PNG 尺寸");
        assert_eq!(dims.width, 512);
        assert_eq!(dims.height, 256);
    }

    #[test]
    fn probes_gif_dimensions() {
        let mut bytes = b"GIF89a".to_vec();
        bytes.extend_from_slice(&320u16.to_le_bytes());
        bytes.extend_from_slice(&240u16.to_le_bytes());
        bytes.extend_from_slice(&[0, 0, 0]);

        let dims = probe(&bytes).expect("应当读出 GIF 尺寸");
        assert_eq!(dims.width, 320);
        assert_eq!(dims.height, 240);
    }

    #[test]
    fn probes_webp_lossy_dimensions() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&100u32.to_le_bytes());
        bytes.extend_from_slice(b"WEBP");
        bytes.extend_from_slice(b"VP8 ");
        bytes.extend_from_slice(&[0, 0, 0, 0]); // 块大小
        bytes.extend_from_slice(&[0, 0, 0]); // 3 字节帧标签
        bytes.extend_from_slice(&[0x9D, 0x01, 0x2A]); // 同步码
        bytes.extend_from_slice(&100u16.to_le_bytes()); // 宽 14 位
        bytes.extend_from_slice(&200u16.to_le_bytes()); // 高 14 位

        let dims = probe(&bytes).expect("应当读出 WebP 尺寸");
        assert_eq!(dims.width, 100);
        assert_eq!(dims.height, 200);
    }

    #[test]
    fn probes_webp_lossless_dimensions() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&100u32.to_le_bytes());
        bytes.extend_from_slice(b"WEBP");
        bytes.extend_from_slice(b"VP8L");
        bytes.extend_from_slice(&[0, 0, 0, 0]); // 帧大小
        bytes.push(0x2F); // 签名
                                        // 宽 - 1 = 63，高 - 1 = 127
        let packed = 63u32 | (127u32 << 14);
        bytes.extend_from_slice(&packed.to_le_bytes());

        let dims = probe(&bytes).expect("应当读出 WebP 尺寸");
        assert_eq!(dims.width, 64);
        assert_eq!(dims.height, 128);
    }

    #[test]
    fn probes_webp_extended_dimensions() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&100u32.to_le_bytes());
        bytes.extend_from_slice(b"WEBP");
        bytes.extend_from_slice(b"VP8X");
        bytes.extend_from_slice(&[0, 0, 0, 0]); // 帧大小
        bytes.extend_from_slice(&[0x10, 0, 0, 0]); // 标志
        bytes.extend_from_slice(&[0, 0, 0]); // 画布宽 - 1（3 字节小端）
        bytes.extend_from_slice(&[0, 0, 0]); // 画布高 - 1

        let dims = probe(&bytes).expect("应当读出 WebP 尺寸");
        assert_eq!(dims.width, 0);
        assert_eq!(dims.height, 0);
    }

    /// 构造一个 JPEG：SOI + APP0 段 + SOF0 段。
    fn jpeg_bytes(width: u16, height: u16) -> Vec<u8> {
        let mut out = vec![0xFF, 0xD8];
        // APP0 段：长度 16（含长度字段），内容随便。
        out.push(0xFF);
        out.push(0xE0);
        out.extend_from_slice(&16u16.to_be_bytes());
        out.extend_from_slice(&[0u8; 14]);
        // SOF0 段：长度 17，1 字节精度 + 2 高 + 2 宽 + 3 通道。
        out.push(0xFF);
        out.push(0xC0);
        out.extend_from_slice(&17u16.to_be_bytes());
        out.push(8); // 精度
        out.extend_from_slice(&height.to_be_bytes());
        out.extend_from_slice(&width.to_be_bytes());
        out.extend_from_slice(&[3, 1, 0x11, 0]);
        out
    }

    #[test]
    fn probes_jpeg_dimensions() {
        let dims = probe(&jpeg_bytes(640, 480)).expect("应当读出 JPEG 尺寸");
        assert_eq!(dims.width, 640);
        assert_eq!(dims.height, 480);
    }

    #[test]
    fn probes_jpeg_dimensions_from_progressive_sof2() {
        let mut bytes = jpeg_bytes(100, 200);
        // 把 SOF0 标记改成 SOF2（渐进式 JPEG）。
        let sof_pos = bytes.windows(2).position(|w| w == [0xFF, 0xC0]).unwrap();
        bytes[sof_pos + 1] = 0xC2;

        let dims = probe(&bytes).expect("应当读出 SOF2 的尺寸");
        assert_eq!(dims.width, 100);
        assert_eq!(dims.height, 200);
    }

    #[test]
    fn returns_none_for_unknown_format() {
        assert!(probe(b"<html></html>").is_none());
        assert!(probe(b"").is_none());
    }

    #[test]
    fn returns_none_when_header_is_truncated() {
        assert!(probe(PNG_MAGIC.as_ref()).is_none());
        // PNG 魔数对但 IHDR 不完整
        let mut truncated = PNG_MAGIC.to_vec();
        truncated.extend_from_slice(&13u32.to_be_bytes());
        assert!(probe(&truncated).is_none());
    }

    #[test]
    fn jpeg_without_sof_yields_none() {
        // 只有 SOI + 一个 APP0 段，没有 SOF
        let mut bytes = vec![0xFF, 0xD8, 0xFF, 0xE0];
        bytes.extend_from_slice(&16u16.to_be_bytes());
        bytes.extend_from_slice(&[0u8; 14]);
        assert!(probe(&bytes).is_none());
    }

    #[test]
    fn jpeg_scan_stops_at_sos() {
        // SOS 之后是压缩数据，即使后面碰巧有 SOF 字节也不能误判
        let mut bytes = vec![0xFF, 0xD8];
        bytes.push(0xFF);
        bytes.push(0xDA);
        bytes.extend_from_slice(&2u16.to_be_bytes());
        bytes.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x11, 0x08, 0x01, 0x90, 0x00, 0x64]);

        assert!(probe(&bytes).is_none());
    }

    #[test]
    fn jpeg_handles_ff_padding_before_marker() {
        let mut bytes = vec![0xFF, 0xD8];
        bytes.extend_from_slice(&[0xFF, 0xFF, 0xFF]);
        bytes.push(0xC0);
        bytes.extend_from_slice(&17u16.to_be_bytes());
        bytes.push(8);
        bytes.extend_from_slice(&480u16.to_be_bytes());
        bytes.extend_from_slice(&640u16.to_be_bytes());
        bytes.extend_from_slice(&[3, 1, 0x11, 0]);

        let dims = probe(&bytes).expect("应当跳过 0xFF 填充读出尺寸");
        assert_eq!(dims.width, 640);
        assert_eq!(dims.height, 480);
    }
}
