//! Ultra HDR v1 + ISO/IEC 21496-1 双标准兼容单文件增益图编码流水线
//!
//! # 规范结构
//! 1. **主图像 (Primary JPEG)**: AgX 色调映射 + SDR 白点对齐后的基准 SDR JPEG，含：
//!    - `APP1`: GContainer XMP 清单 (`Container:Directory` -> `Primary` + `GainMap`)
//!    - `APP2`: 标准 sRGB IEC61966-2.1 ICC v2.1 色彩配置文件 (`ICC_PROFILE\0`)
//!    - `APP2`: ISO/IEC 21496-1 主图 4 字节版本头 (`urn:iso:std:iso:ts:21496:-1\0`)
//!    - `APP2`: CIPA DC-007 Multi-Picture Format (`MPF\0`) 大端 IFD 与双向字节偏移表
//! 2. **增益图 (Gain Map JPEG)**: 1/2 分辨率灰度对数增益图，自携带：
//!    - `APP1`: 独立 Adobe/Google `hdrgm:*` XMP 元数据
//!    - `APP2`: ISO/IEC 21496-1 二进制全量增益图元数据（供 iOS 18+ / Android 15+ 统一识别）

use super::convert::{frame_to_rgb8, read_fp16_rgb, srgb_to_linear};
use super::jpeg::encode_rgb8_to_jpeg;
use super::{EncodedFile, EncodedOutput, ImagePipeline};
use crate::model::{RawCapturedFrame, ScreenColorFormat};
use image::codecs::jpeg::JpegEncoder;
use image::{ColorType, ImageEncoder};
use rayon::prelude::*;
use std::io::Cursor;
use std::sync::OnceLock;
use tracing::info;

/// Adobe / Google XMP APP1 命名空间标识
const XMP_NAMESPACE_IDENTIFIER: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";

/// ISO/IEC 21496-1 APP2 URN 命名空间标识 (含空终止符共 28 字节)
const ISO_21496_1_URN: &[u8] = b"urn:iso:std:iso:ts:21496:-1\0";

/// JPEG APP2 ICC Profile 块前缀 (`ICC_PROFILE\0` + chunk_seq 1 + total_chunks 1)
const ICC_PROFILE_APP2_HEADER: &[u8] = b"ICC_PROFILE\0\x01\x01";

/// SDR 与 HDR 亮度防零除偏移量 (ISO 21496-1 / libultrahdr 推荐默认值 1/64)
const OFFSET_SDR: f32 = 0.015625;
const OFFSET_HDR: f32 = 0.015625;

/// ISO 21496-1 有理数定点缩放精度分母
const ISO_RATIONAL_DENOM: u32 = 1_000_000;

/// sRGB ICC Profile 缓存（零重复构造开销）
static SRGB_ICC_APP2_SEGMENT: OnceLock<Vec<u8>> = OnceLock::new();

/// Ultra HDR 单文件增益图编码流水线
#[derive(Default, Debug, Clone, Copy)]
pub struct UltraHdrPipeline;

impl ImagePipeline for UltraHdrPipeline {
    fn format_id(&self) -> &'static str {
        "ultra_hdr"
    }

    fn display_name(&self) -> &'static str {
        "Ultra HDR (.jpg 单文件兼容增益图)"
    }

    fn is_hdr_capable(&self) -> bool {
        true
    }

    fn process(&self, frame: &RawCapturedFrame, quality: u8) -> Result<EncodedOutput, String> {
        let q = quality.clamp(1, 100);

        match frame.format {
            ScreenColorFormat::SdrBgra8 => {
                let rgb = frame_to_rgb8(frame);
                let bytes = encode_rgb8_to_jpeg(&rgb, frame.width, frame.height, q)?;
                Ok(EncodedOutput {
                    primary: EncodedFile {
                        extension: "jpg",
                        data: bytes,
                        is_hdr: false,
                    },
                    secondary: None,
                })
            }
            ScreenColorFormat::HdrScRgbFp16 => {
                let (primary, _) = self.encode_with_sdr_base(frame, q)?;
                Ok(EncodedOutput {
                    primary,
                    secondary: None,
                })
            }
        }
    }
}

impl UltraHdrPipeline {
    /// 编码 Ultra HDR 并返回经 AgX 色调映射的基准 SDR RGB8 缓冲，供双轨模式零重复开销复用
    pub fn encode_with_sdr_base(
        &self,
        frame: &RawCapturedFrame,
        quality: u8,
    ) -> Result<(EncodedFile, Vec<u8>), String> {
        let q = quality.clamp(1, 100);
        let base_sdr_rgb = frame_to_rgb8(frame);

        if frame.format == ScreenColorFormat::SdrBgra8 {
            let bytes = encode_rgb8_to_jpeg(&base_sdr_rgb, frame.width, frame.height, q)?;
            return Ok((
                EncodedFile {
                    extension: "jpg",
                    data: bytes,
                    is_hdr: false,
                },
                base_sdr_rgb,
            ));
        }

        let width = frame.width;
        let height = frame.height;
        let inv_white = 1.0 / frame.sdr_white_scale.max(0.1);

        // 1. 编码主图基准 SDR JPEG
        let base_jpeg_bytes = encode_rgb8_to_jpeg(&base_sdr_rgb, width, height, q)?;

        // 2. 并行计算 1/2 分辨率 2x2 块均值线性空间对数增益图 (BT.709 线性亮度 Y_hdr / Y_sdr)
        let gm_w = (width / 2).max(1);
        let gm_h = (height / 2).max(1);
        let row_stats: Vec<(Vec<f32>, Vec<f32>, usize)> = (0..gm_h)
            .into_par_iter()
            .map(|gy| {
                let mut gains = Vec::with_capacity(gm_w);
                let mut hdr_lumas = Vec::with_capacity(gm_w);
                let mut hdr_count = 0usize;

                let y0 = (gy * 2).min(height.saturating_sub(1));
                let y1 = (gy * 2 + 1).min(height.saturating_sub(1));

                for gx in 0..gm_w {
                    let x0 = (gx * 2).min(width.saturating_sub(1));
                    let x1 = (gx * 2 + 1).min(width.saturating_sub(1));

                    let (y_hdr, y_sdr) =
                        sample_2x2_block_luminance(frame, &base_sdr_rgb, inv_white, x0, x1, y0, y1);
                    if y_hdr > 1.05 {
                        hdr_count += 1;
                    }

                    let ratio = (y_hdr + OFFSET_HDR) / (y_sdr + OFFSET_SDR);
                    gains.push(ratio.max(1e-4).log2());
                    hdr_lumas.push(y_hdr);
                }

                (gains, hdr_lumas, hdr_count)
            })
            .collect();

        let total_gm_pixels = gm_w * gm_h;
        let mut log_gains = Vec::with_capacity(total_gm_pixels);
        let mut peak_lumas = Vec::with_capacity(total_gm_pixels);
        let mut hdr_pixel_count = 0usize;
        for (gains, lumas, cnt) in row_stats {
            log_gains.extend_from_slice(&gains);
            peak_lumas.extend_from_slice(&lumas);
            hdr_pixel_count += cnt;
        }

        // 3. 基于 1024-bin 直方图计算稳健动态增益上下限（小图保持精确极值），防止单颗坏点/噪点拉爆 HDRCapacityMax
        let (raw_min_g, raw_max_g) = compute_robust_gain_bounds(&log_gains);
        let gain_map_min = raw_min_g.clamp(-1.0, 0.0);
        let gain_map_max = raw_max_g.clamp(0.25, 6.0);
        let span = (gain_map_max - gain_map_min).max(0.01);

        let gainmap_luma: Vec<u8> = log_gains
            .par_iter()
            .map(|&g| {
                let norm = ((g - gain_map_min) / span).clamp(0.0, 1.0);
                (norm * 255.0 + 0.5) as u8
            })
            .collect();

        // 4. 编码增益图 JPEG 并注入 hdrgm APP1 XMP + ISO 21496-1 APP2 二进制元数据
        let mut gm_buf = Cursor::new(Vec::with_capacity(gainmap_luma.len() / 4));
        JpegEncoder::new_with_quality(&mut gm_buf, 85)
            .write_image(&gainmap_luma, gm_w as u32, gm_h as u32, ColorType::L8.into())
            .map_err(|e| format!("Gainmap JPEG 编码失败: {:?}", e))?;
        let raw_gm_jpeg = gm_buf.into_inner();
        let gm_jpeg_with_meta =
            inject_gainmap_metadata(&raw_gm_jpeg, gain_map_min, gain_map_max)?;

        // 5. 组装符合 Ultra HDR v1 (GContainer + MPF + sRGB ICC) 与 ISO 21496-1 规范的单文件
        let ultra_hdr_bytes = assemble_ultra_hdr_file(&base_jpeg_bytes, &gm_jpeg_with_meta)?;

        // 6. 结构化 HDR 动态范围诊断埋点，方便定位白点/片源峰値问题
        let sdr_white_nits = (frame.sdr_white_scale.max(0.1) * 80.0).round() as u32;
        let peak_linear = compute_percentile(&peak_lumas, 0.9995, 0.0, 128.0).max(0.0);
        let peak_nits = peak_linear * (frame.sdr_white_scale.max(0.1) * 80.0);
        let hdr_pct = if total_gm_pixels > 0 {
            (hdr_pixel_count as f32 / total_gm_pixels as f32) * 100.0
        } else {
            0.0
        };
        let primary_kb = ultra_hdr_bytes.len().saturating_sub(gm_jpeg_with_meta.len()) / 1024;
        let gm_kb = gm_jpeg_with_meta.len() / 1024;
        info!(
            "🌈 [UltraHdrPipeline] HDR分析: SDR白点={} nits, p99.95峰值={:.0} nits ({:.2}x), 超SDR像素={:.1}%, GainMap=[{:.3}, {:.3}], 主图={} KB, 增益图={} KB",
            sdr_white_nits, peak_nits, peak_linear, hdr_pct, gain_map_min, gain_map_max, primary_kb, gm_kb
        );

        Ok((
            EncodedFile {
                extension: "jpg",
                data: ultra_hdr_bytes,
                is_hdr: true,
            },
            base_sdr_rgb,
        ))
    }
}

/// 读取 2x2 像素块并求平均 BT.709 线性 HDR/SDR 亮度（保留负数色域贡献后再限幅，兼顾 Rec.2020 广色域）
#[inline]
fn sample_2x2_block_luminance(
    frame: &RawCapturedFrame,
    base_sdr_rgb: &[u8],
    inv_white: f32,
    x0: usize,
    x1: usize,
    y0: usize,
    y1: usize,
) -> (f32, f32) {
    let coords = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)];
    let mut sum_hdr = 0.0f32;
    let mut sum_sdr = 0.0f32;

    for (sx, sy) in coords {
        let row_start = sy * frame.row_pitch;
        let row_end = (row_start + frame.width * 8).min(frame.data.len());
        let (r_raw, g_raw, b_raw) = if row_start < row_end {
            read_fp16_rgb(&frame.data[row_start..row_end], sx)
        } else {
            (0.0, 0.0, 0.0)
        };

        let r_lin = if r_raw.is_finite() { r_raw * inv_white } else { 0.0 };
        let g_lin = if g_raw.is_finite() { g_raw * inv_white } else { 0.0 };
        let b_lin = if b_raw.is_finite() { b_raw * inv_white } else { 0.0 };
        sum_hdr += (0.2126 * r_lin + 0.7152 * g_lin + 0.0722 * b_lin).max(0.0);

        let sdr_idx = (sy * frame.width + sx) * 3;
        if sdr_idx + 2 < base_sdr_rgb.len() {
            let r_sdr = srgb_to_linear(base_sdr_rgb[sdr_idx] as f32 / 255.0);
            let g_sdr = srgb_to_linear(base_sdr_rgb[sdr_idx + 1] as f32 / 255.0);
            let b_sdr = srgb_to_linear(base_sdr_rgb[sdr_idx + 2] as f32 / 255.0);
            sum_sdr += (0.2126 * r_sdr + 0.7152 * g_sdr + 0.0722 * b_sdr).max(0.0);
        }
    }

    (sum_hdr * 0.25, sum_sdr * 0.25)
}

/// 基于 1024-bin O(N) 直方图估算稳健对数增益边界（小样本 < 64 走精确极值）
fn compute_robust_gain_bounds(values: &[f32]) -> (f32, f32) {
    if values.len() < 64 {
        return values
            .iter()
            .fold((0.0f32, 0.25f32), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    }
    let lo = compute_percentile(values, 0.0005, -1.0, 6.0).min(0.0);
    let hi = compute_percentile(values, 0.9995, -1.0, 6.0).max(0.25);
    (lo, hi)
}

/// 计算指定范围 `[range_min, range_max]` 内样本的 1024-bin 分位数
fn compute_percentile(values: &[f32], q: f32, range_min: f32, range_max: f32) -> f32 {
    if values.is_empty() {
        return range_min;
    }
    const BINS: usize = 1024;
    let mut hist = [0u32; BINS];
    let span = (range_max - range_min).max(1e-6);
    let mut count = 0u32;

    for &v in values {
        if !v.is_finite() {
            continue;
        }
        let norm = ((v - range_min) / span).clamp(0.0, 1.0);
        let idx = ((norm * (BINS - 1) as f32) as usize).min(BINS - 1);
        hist[idx] += 1;
        count += 1;
    }

    if count == 0 {
        return range_min;
    }

    let target_rank = if q >= 0.5 {
        ((count as f32 * q).floor() as u32).clamp(1, count)
    } else {
        ((count as f32 * q).ceil() as u32).clamp(1, count)
    };
    let mut acc = 0u32;
    for (idx, &bin_count) in hist.iter().enumerate() {
        acc += bin_count;
        if acc >= target_rank {
            return range_min + (idx as f32 / (BINS - 1) as f32) * span;
        }
    }
    range_max
}

/// 拆分 JPEG 字节流为 `(SOI + 可选 JFIF APP0, 其余字节)`
fn split_after_soi_and_app0(jpeg: &[u8]) -> Result<(&[u8], &[u8]), String> {
    if jpeg.len() < 4 || jpeg[0] != 0xFF || jpeg[1] != 0xD8 {
        return Err("JPEG 缺少有效的 SOI 起始标记".to_string());
    }
    if jpeg.len() >= 6 && jpeg[2] == 0xFF && jpeg[3] == 0xE0 {
        let seg_len = u16::from_be_bytes([jpeg[4], jpeg[5]]) as usize;
        let split_at = 4 + seg_len;
        if split_at <= jpeg.len() {
            return Ok((&jpeg[..split_at], &jpeg[split_at..]));
        }
    }
    Ok((&jpeg[..2], &jpeg[2..]))
}

/// 构造标准 APP1 XMP JPEG 段
fn build_app1_xmp_segment(xmp_xml: &str) -> Result<Vec<u8>, String> {
    let payload_len = XMP_NAMESPACE_IDENTIFIER.len() + xmp_xml.len();
    if payload_len + 2 > u16::MAX as usize {
        return Err("XMP 元数据长度超出单个 JPEG APP1 段上限 (64KB)".to_string());
    }
    let marker_len = (payload_len + 2) as u16;
    let mut seg = Vec::with_capacity(2 + marker_len as usize);
    seg.extend_from_slice(&[0xFF, 0xE1]);
    seg.extend_from_slice(&marker_len.to_be_bytes());
    seg.extend_from_slice(XMP_NAMESPACE_IDENTIFIER);
    seg.extend_from_slice(xmp_xml.as_bytes());
    Ok(seg)
}

/// 构造主图 ISO/IEC 21496-1 版本识别 APP2 段 (4 字节头：min_version=0, writer_version=0，总长 36 字节)
fn build_app2_iso_primary_version_segment() -> Vec<u8> {
    let marker_len = (2 + ISO_21496_1_URN.len() + 4) as u16; // 34
    let mut seg = Vec::with_capacity(2 + marker_len as usize);
    seg.extend_from_slice(&[0xFF, 0xE2]);
    seg.extend_from_slice(&marker_len.to_be_bytes());
    seg.extend_from_slice(ISO_21496_1_URN);
    seg.extend_from_slice(&0u16.to_be_bytes()); // minimum_version = 0
    seg.extend_from_slice(&0u16.to_be_bytes()); // writer_version = 0
    seg
}

/// 构造增益图 ISO/IEC 21496-1 全量二进制元数据 APP2 段（61 字节大端定点数载荷，总长 93 字节）
fn build_app2_iso_gainmap_metadata_segment(gain_map_min: f32, gain_map_max: f32) -> Vec<u8> {
    let alt_headroom_n = ((gain_map_max.max(0.0) * ISO_RATIONAL_DENOM as f32).round()) as u32;
    let min_n = (gain_map_min * ISO_RATIONAL_DENOM as f32).round() as i32;
    let max_n = (gain_map_max * ISO_RATIONAL_DENOM as f32).round() as i32;

    let marker_len = (2 + ISO_21496_1_URN.len() + 61) as u16; // 91
    let mut seg = Vec::with_capacity(2 + marker_len as usize);
    seg.extend_from_slice(&[0xFF, 0xE2]);
    seg.extend_from_slice(&marker_len.to_be_bytes());
    seg.extend_from_slice(ISO_21496_1_URN);

    // 1. 版本与控制标志 (5 bytes)
    seg.extend_from_slice(&0u16.to_be_bytes()); // minimum_version = 0
    seg.extend_from_slice(&0u16.to_be_bytes()); // writer_version = 0
    // flags: bit7=0 (单通道灰度), bit6=1 (use_base_colour_space = sRGB), bits5..0=0
    seg.push(0x40u8);

    // 2. 动态范围 Headroom 有理数对 (16 bytes)
    seg.extend_from_slice(&0u32.to_be_bytes()); // base_hdr_headroom numerator = 0 (SDR)
    seg.extend_from_slice(&1u32.to_be_bytes()); // base_hdr_headroom denominator = 1
    seg.extend_from_slice(&alt_headroom_n.to_be_bytes());
    seg.extend_from_slice(&ISO_RATIONAL_DENOM.to_be_bytes());

    // 3. 单通道增益图映射参数 (40 bytes)
    seg.extend_from_slice(&min_n.to_be_bytes());
    seg.extend_from_slice(&ISO_RATIONAL_DENOM.to_be_bytes());
    seg.extend_from_slice(&max_n.to_be_bytes());
    seg.extend_from_slice(&ISO_RATIONAL_DENOM.to_be_bytes());
    seg.extend_from_slice(&1u32.to_be_bytes()); // gamma = 1 / 1
    seg.extend_from_slice(&1u32.to_be_bytes());
    seg.extend_from_slice(&1i32.to_be_bytes()); // base_offset = 1 / 64 (0.015625)
    seg.extend_from_slice(&64u32.to_be_bytes());
    seg.extend_from_slice(&1i32.to_be_bytes()); // alternate_offset = 1 / 64 (0.015625)
    seg.extend_from_slice(&64u32.to_be_bytes());

    debug_assert_eq!(seg.len(), 93);
    seg
}

fn push_icc_tag(
    sig: &'static [u8; 4],
    payload: &[u8],
    data_section: &mut Vec<u8>,
    tag_records: &mut Vec<(&'static [u8; 4], u32, u32)>,
) {
    const TABLE_BASE_OFFSET: u32 = 128 + 4 + 9 * 12; // 240
    let offset = TABLE_BASE_OFFSET + data_section.len() as u32;
    let size = payload.len() as u32;
    data_section.extend_from_slice(payload);
    while data_section.len() % 4 != 0 {
        data_section.push(0);
    }
    tag_records.push((sig, offset, size));
}

/// 构造符合 ICC v2.1 规范的最小标准 sRGB IEC61966-2.1 配置文件（D50 适配原色矩阵 + 256 点 IEC LUT）
fn build_srgb_icc_profile() -> Vec<u8> {
    let mut data_section: Vec<u8> = Vec::with_capacity(768);
    let mut tag_records: Vec<(&'static [u8; 4], u32, u32)> = Vec::with_capacity(9);
    const TABLE_BASE_OFFSET: u32 = 128 + 4 + 9 * 12; // 240

    // 1. desc (textDescriptionType)
    let ascii = b"sRGB IEC61966-2.1\0";
    let mut desc = Vec::with_capacity(90 + ascii.len());
    desc.extend_from_slice(b"desc");
    desc.extend_from_slice(&0u32.to_be_bytes());
    desc.extend_from_slice(&(ascii.len() as u32).to_be_bytes());
    desc.extend_from_slice(ascii);
    desc.extend_from_slice(&0u32.to_be_bytes()); // Unicode language code
    desc.extend_from_slice(&0u32.to_be_bytes()); // Unicode count
    desc.extend_from_slice(&0u16.to_be_bytes()); // ScriptCode code
    desc.push(0); // ScriptCode count
    desc.extend_from_slice(&[0u8; 67]); // ScriptCode fixed buffer
    push_icc_tag(b"desc", &desc, &mut data_section, &mut tag_records);

    // 2. cprt (textType)
    let mut cprt = Vec::with_capacity(24);
    cprt.extend_from_slice(b"text");
    cprt.extend_from_slice(&0u32.to_be_bytes());
    cprt.extend_from_slice(b"Public Domain\0");
    push_icc_tag(b"cprt", &cprt, &mut data_section, &mut tag_records);

    // 3. wtpt / rXYZ / gXYZ / bXYZ (XYZType, s15Fixed16 BE)
    let make_xyz = |x: i32, y: i32, z: i32| -> Vec<u8> {
        let mut v = Vec::with_capacity(20);
        v.extend_from_slice(b"XYZ ");
        v.extend_from_slice(&0u32.to_be_bytes());
        v.extend_from_slice(&x.to_be_bytes());
        v.extend_from_slice(&y.to_be_bytes());
        v.extend_from_slice(&z.to_be_bytes());
        v
    };
    push_icc_tag(b"wtpt", &make_xyz(0x0000_F351, 0x0001_0000, 0x0001_16CC), &mut data_section, &mut tag_records);
    push_icc_tag(b"rXYZ", &make_xyz(0x0000_6FA2, 0x0000_38F5, 0x0000_0390), &mut data_section, &mut tag_records);
    push_icc_tag(b"gXYZ", &make_xyz(0x0000_6299, 0x0000_B785, 0x0000_18DA), &mut data_section, &mut tag_records);
    push_icc_tag(b"bXYZ", &make_xyz(0x0000_24A0, 0x0000_0F84, 0x0000_B6CF), &mut data_section, &mut tag_records);

    // 4. rTRC / gTRC / bTRC (256-entry IEC 61966-2.1 曲线共享同一块曲线数据)
    let mut trc = Vec::with_capacity(12 + 512);
    trc.extend_from_slice(b"curv");
    trc.extend_from_slice(&0u32.to_be_bytes());
    trc.extend_from_slice(&256u32.to_be_bytes());
    for i in 0..256u32 {
        let lin = srgb_to_linear(i as f32 / 255.0);
        let entry = (lin * 65535.0 + 0.5).clamp(0.0, 65535.0) as u16;
        trc.extend_from_slice(&entry.to_be_bytes());
    }
    let trc_offset = TABLE_BASE_OFFSET + data_section.len() as u32;
    let trc_size = trc.len() as u32;
    data_section.extend_from_slice(&trc);
    tag_records.push((b"rTRC", trc_offset, trc_size));
    tag_records.push((b"gTRC", trc_offset, trc_size));
    tag_records.push((b"bTRC", trc_offset, trc_size));

    let total_size = TABLE_BASE_OFFSET as usize + data_section.len();
    let mut icc = Vec::with_capacity(total_size);

    // 128-byte ICC v2.1 Header
    icc.extend_from_slice(&(total_size as u32).to_be_bytes());
    icc.extend_from_slice(&0u32.to_be_bytes()); // Preferred CMM
    icc.extend_from_slice(&0x0210_0000u32.to_be_bytes()); // Version 2.1.0
    icc.extend_from_slice(b"mntr"); // Display device class
    icc.extend_from_slice(b"RGB "); // Color space
    icc.extend_from_slice(b"XYZ "); // PCS
    icc.extend_from_slice(&2024u16.to_be_bytes());
    icc.extend_from_slice(&1u16.to_be_bytes());
    icc.extend_from_slice(&1u16.to_be_bytes());
    icc.extend_from_slice(&[0u8; 6]); // hh:mm:ss
    icc.extend_from_slice(b"acsp"); // Profile file signature
    icc.extend_from_slice(b"MSFT"); // Primary platform
    icc.extend_from_slice(&0u32.to_be_bytes()); // Flags
    icc.extend_from_slice(&0u32.to_be_bytes()); // Device manufacturer
    icc.extend_from_slice(&0u32.to_be_bytes()); // Device model
    icc.extend_from_slice(&0u64.to_be_bytes()); // Device attributes
    icc.extend_from_slice(&0u32.to_be_bytes()); // Rendering intent = Perceptual
    icc.extend_from_slice(&0x0000_F6D6u32.to_be_bytes()); // PCS illuminant D50 X
    icc.extend_from_slice(&0x0001_0000u32.to_be_bytes()); // PCS illuminant D50 Y
    icc.extend_from_slice(&0x0000_D32Du32.to_be_bytes()); // PCS illuminant D50 Z
    icc.extend_from_slice(&0u32.to_be_bytes()); // Profile creator
    icc.extend_from_slice(&[0u8; 44]); // Profile ID + reserved

    // Tag count + 9 Tag Table entries
    icc.extend_from_slice(&(tag_records.len() as u32).to_be_bytes());
    for (sig, offset, size) in tag_records {
        icc.extend_from_slice(sig);
        icc.extend_from_slice(&offset.to_be_bytes());
        icc.extend_from_slice(&size.to_be_bytes());
    }
    icc.extend_from_slice(&data_section);
    icc
}

/// 获取缓存的标准 sRGB APP2 ICC_PROFILE JPEG 段
fn get_app2_icc_srgb_segment() -> &'static [u8] {
    SRGB_ICC_APP2_SEGMENT.get_or_init(|| {
        let icc = build_srgb_icc_profile();
        let marker_len = (2 + ICC_PROFILE_APP2_HEADER.len() + icc.len()) as u16;
        let mut seg = Vec::with_capacity(2 + marker_len as usize);
        seg.extend_from_slice(&[0xFF, 0xE2]);
        seg.extend_from_slice(&marker_len.to_be_bytes());
        seg.extend_from_slice(ICC_PROFILE_APP2_HEADER);
        seg.extend_from_slice(&icc);
        seg
    })
}

/// 为增益图 JPEG 注入 Adobe/Google hdrgm APP1 XMP 与 ISO/IEC 21496-1 APP2 元数据段
fn inject_gainmap_metadata(
    raw_gm_jpeg: &[u8],
    gain_map_min: f32,
    gain_map_max: f32,
) -> Result<Vec<u8>, String> {
    let (head, tail) = split_after_soi_and_app0(raw_gm_jpeg)?;
    let xmp_xml = format!(
        r#"<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="Adobe XMP Core 5.1.2"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description rdf:about="" xmlns:hdrgm="http://ns.adobe.com/hdr-gain-map/1.0/" hdrgm:Version="1.0" hdrgm:GainMapMin="{:.6}" hdrgm:GainMapMax="{:.6}" hdrgm:Gamma="1.000000" hdrgm:OffsetSDR="{:.6}" hdrgm:OffsetHDR="{:.6}" hdrgm:HDRCapacityMin="0.000000" hdrgm:HDRCapacityMax="{:.6}" hdrgm:BaseRenditionIsHDR="False"/></rdf:RDF></x:xmpmeta>"#,
        gain_map_min, gain_map_max, OFFSET_SDR, OFFSET_HDR, gain_map_max
    );
    let xmp_seg = build_app1_xmp_segment(&xmp_xml)?;
    let iso_seg = build_app2_iso_gainmap_metadata_segment(gain_map_min, gain_map_max);

    let mut out = Vec::with_capacity(head.len() + xmp_seg.len() + iso_seg.len() + tail.len());
    out.extend_from_slice(head);
    out.extend_from_slice(&xmp_seg);
    out.extend_from_slice(&iso_seg);
    out.extend_from_slice(tail);
    Ok(out)
}

/// 构造 CIPA DC-007 APP2 Multi-Picture Format (MPF) 段 (固定 90 字节)
fn build_app2_mpf_segment(
    primary_size: u32,
    gainmap_size: u32,
    gainmap_offset_from_mp_endian: u32,
) -> [u8; 90] {
    let mut seg = Vec::with_capacity(90);
    // APP2 标记 + 长度 (88 bytes = 2 len + 4 "MPF\0" + 82 TIFF/IFD/Entries)
    seg.extend_from_slice(&[0xFF, 0xE2, 0x00, 0x58]);
    seg.extend_from_slice(b"MPF\0");

    // Big-Endian TIFF Header ("MM\0*") + First IFD Offset (8)
    seg.extend_from_slice(b"MM\0*");
    seg.extend_from_slice(&8u32.to_be_bytes());

    // MP Index IFD: 3 Tags
    seg.extend_from_slice(&3u16.to_be_bytes());
    // Tag 0xB000: MPFVersion = "0100" (Type UNDEFINED=7, Count 4)
    seg.extend_from_slice(&0xB000u16.to_be_bytes());
    seg.extend_from_slice(&7u16.to_be_bytes());
    seg.extend_from_slice(&4u32.to_be_bytes());
    seg.extend_from_slice(b"0100");
    // Tag 0xB001: NumberOfImages = 2 (Type LONG=4, Count 1)
    seg.extend_from_slice(&0xB001u16.to_be_bytes());
    seg.extend_from_slice(&4u16.to_be_bytes());
    seg.extend_from_slice(&1u32.to_be_bytes());
    seg.extend_from_slice(&2u32.to_be_bytes());
    // Tag 0xB002: MPEntry (Type UNDEFINED=7, Count 32, Offset 50)
    seg.extend_from_slice(&0xB002u16.to_be_bytes());
    seg.extend_from_slice(&7u16.to_be_bytes());
    seg.extend_from_slice(&32u32.to_be_bytes());
    seg.extend_from_slice(&50u32.to_be_bytes());

    // Next IFD Offset = 0
    seg.extend_from_slice(&0u32.to_be_bytes());

    // MPEntry #0: Primary (Baseline MP Primary Image = 0x00030000，与 libultrahdr / Skia 对齐)
    seg.extend_from_slice(&0x0003_0000u32.to_be_bytes());
    seg.extend_from_slice(&primary_size.to_be_bytes());
    seg.extend_from_slice(&0u32.to_be_bytes());
    seg.extend_from_slice(&0u16.to_be_bytes());
    seg.extend_from_slice(&0u16.to_be_bytes());

    // MPEntry #1: GainMap
    seg.extend_from_slice(&0x0000_0000u32.to_be_bytes());
    seg.extend_from_slice(&gainmap_size.to_be_bytes());
    seg.extend_from_slice(&gainmap_offset_from_mp_endian.to_be_bytes());
    seg.extend_from_slice(&0u16.to_be_bytes());
    seg.extend_from_slice(&0u16.to_be_bytes());

    seg.try_into().expect("APP2 MPF 段固定长度为 90 字节")
}

/// 将基准 JPEG 与带双模元数据的增益图 JPEG 封包为标准 Ultra HDR + ISO 21496-1 容器
fn assemble_ultra_hdr_file(
    base_jpeg: &[u8],
    gainmap_jpeg: &[u8],
) -> Result<Vec<u8>, String> {
    let (head, tail) = split_after_soi_and_app0(base_jpeg)?;

    // 主图 GContainer XMP 清单 (严格遵循 Container:Item + Item:* 命名空间属性)
    let primary_xmp_xml = format!(
        r#"<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="Adobe XMP Core 5.1.2"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description rdf:about="" xmlns:hdrgm="http://ns.adobe.com/hdr-gain-map/1.0/" xmlns:Container="http://ns.google.com/photos/1.0/container/" xmlns:Item="http://ns.google.com/photos/1.0/container/item/" hdrgm:Version="1.0"><Container:Directory><rdf:Seq><rdf:li rdf:parseType="Resource"><Container:Item Item:Semantic="Primary" Item:Mime="image/jpeg"/></rdf:li><rdf:li rdf:parseType="Resource"><Container:Item Item:Semantic="GainMap" Item:Mime="image/jpeg" Item:Length="{}" Item:Padding="0"/></rdf:li></rdf:Seq></Container:Directory></rdf:Description></rdf:RDF></x:xmpmeta>"#,
        gainmap_jpeg.len()
    );
    let primary_xmp_seg = build_app1_xmp_segment(&primary_xmp_xml)?;
    let icc_seg = get_app2_icc_srgb_segment();
    let primary_iso_seg = build_app2_iso_primary_version_segment();

    const MPF_SEG_LEN: usize = 90;
    let mpf_file_pos = head.len() + primary_xmp_seg.len() + icc_seg.len() + primary_iso_seg.len();
    let mp_endian_file_offset = mpf_file_pos + 8; // 跳过 FF E2 + 2B len + 4B "MPF\0"
    let primary_total_size = mpf_file_pos + MPF_SEG_LEN + tail.len();
    let gainmap_offset = (primary_total_size - mp_endian_file_offset) as u32;

    let mpf_seg = build_app2_mpf_segment(
        primary_total_size as u32,
        gainmap_jpeg.len() as u32,
        gainmap_offset,
    );

    let mut out = Vec::with_capacity(primary_total_size + gainmap_jpeg.len());
    out.extend_from_slice(head);
    out.extend_from_slice(&primary_xmp_seg);
    out.extend_from_slice(icc_seg);
    out.extend_from_slice(&primary_iso_seg);
    out.extend_from_slice(&mpf_seg);
    out.extend_from_slice(tail);
    out.extend_from_slice(gainmap_jpeg);

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::convert::linear_to_srgb;

    fn f32_to_f16_bits(val: f32) -> u16 {
        // 仅用于测试的简易正常范围正数转 FP16
        let bits = val.to_bits();
        let sign = ((bits >> 31) & 1) as u16;
        let exp = ((bits >> 23) & 0xff) as i32 - 127 + 15;
        let mant = ((bits >> 13) & 0x3ff) as u16;
        if val == 0.0 {
            0
        } else if exp <= 0 {
            0
        } else if exp >= 31 {
            (sign << 15) | 0x7C00
        } else {
            (sign << 15) | ((exp as u16) << 10) | mant
        }
    }

    #[test]
    fn test_ultra_hdr_sdr_fallback() {
        let frame = RawCapturedFrame {
            width: 4,
            height: 4,
            format: ScreenColorFormat::SdrBgra8,
            row_pitch: 16,
            sdr_white_scale: 1.0,
            data: vec![255, 0, 0, 255].repeat(16),
        };

        let pipeline = UltraHdrPipeline;
        let out = pipeline.process(&frame, 90).unwrap();
        assert_eq!(out.primary.extension, "jpg");
        assert!(!out.primary.is_hdr);
        assert!(out.secondary.is_none());
        assert_eq!(&out.primary.data[0..2], &[0xFF, 0xD8]);
    }

    /// 严格解析单条 JPEG 流的全部标记段 `(marker_byte, payload_without_len_bytes)`，验证无截断或越界
    fn walk_jpeg_segments(jpeg: &[u8]) -> Vec<(u8, &[u8])> {
        assert!(jpeg.len() >= 4 && jpeg[0] == 0xFF && jpeg[1] == 0xD8, "JPEG 缺少 SOI");
        let mut pos = 2usize;
        let mut segments = Vec::new();
        while pos + 1 < jpeg.len() {
            assert_eq!(jpeg[pos], 0xFF, "JPEG 标记同步失步于偏移 {}", pos);
            let marker = jpeg[pos + 1];
            pos += 2;
            if marker == 0xD9 {
                break; // EOI
            }
            if marker == 0xDA {
                // SOS 之后为熵编码数据直到末尾 EOI
                segments.push((marker, &jpeg[pos..]));
                break;
            }
            if marker == 0x00 || (0xD0..=0xD8).contains(&marker) || marker == 0x01 {
                segments.push((marker, &[]));
                continue;
            }
            assert!(pos + 2 <= jpeg.len(), "JPEG 标记 0x{:02X} 缺少长度字段", marker);
            let seg_len = u16::from_be_bytes([jpeg[pos], jpeg[pos + 1]]) as usize;
            assert!(seg_len >= 2 && pos + seg_len <= jpeg.len(), "JPEG 标记 0x{:02X} 长度越界", marker);
            segments.push((marker, &jpeg[pos + 2..pos + seg_len]));
            pos += seg_len;
        }
        assert_eq!(&jpeg[jpeg.len() - 2..], &[0xFF, 0xD9], "JPEG 末尾缺少 EOI");
        segments
    }

    #[test]
    fn test_ultra_hdr_v1_spec_mpf_xmp_icc_iso_and_luminance_reconstruction() {
        // 构造 8x8 FP16 帧：高光亮度为 4.0 (320 nits @ 80 nits white, 即 sdr_white_scale = 2.0 时归一化为 2.0)
        let mut fp16_data = Vec::new();
        let val_4_0 = f32_to_f16_bits(4.0);
        let val_2_0 = f32_to_f16_bits(2.0);
        for _ in 0..64 {
            fp16_data.extend_from_slice(&val_4_0.to_le_bytes()); // R
            fp16_data.extend_from_slice(&val_2_0.to_le_bytes()); // G
            fp16_data.extend_from_slice(&val_2_0.to_le_bytes()); // B
            fp16_data.extend_from_slice(&val_2_0.to_le_bytes()); // A
        }

        let frame = RawCapturedFrame {
            width: 8,
            height: 8,
            format: ScreenColorFormat::HdrScRgbFp16,
            row_pitch: 64,
            sdr_white_scale: 2.0,
            data: fp16_data,
        };

        let pipeline = UltraHdrPipeline;
        let out = pipeline.process(&frame, 92).unwrap();
        let data = &out.primary.data;
        assert_eq!(out.primary.extension, "jpg");
        assert!(out.primary.is_hdr);
        assert_eq!(&data[0..2], &[0xFF, 0xD8]);

        // 1. 解析定位 APP2 MPF 段与属性校验
        let mpf_pos = data
            .windows(6)
            .position(|w| w[0] == 0xFF && w[1] == 0xE2 && &w[4..6] == b"MP")
            .expect("缺少 APP2 MPF 段");
        assert_eq!(&data[mpf_pos + 4..mpf_pos + 8], b"MPF\0");
        let mp_endian_offset = mpf_pos + 8;
        assert_eq!(&data[mp_endian_offset..mp_endian_offset + 4], b"MM\0*");

        let entries_start = mp_endian_offset + 50;
        let primary_attr = u32::from_be_bytes(data[entries_start..entries_start + 4].try_into().unwrap());
        assert_eq!(primary_attr, 0x0003_0000);
        let primary_size = u32::from_be_bytes(data[entries_start + 4..entries_start + 8].try_into().unwrap()) as usize;
        let gm_size = u32::from_be_bytes(data[entries_start + 20..entries_start + 24].try_into().unwrap()) as usize;
        let gm_rel_offset = u32::from_be_bytes(data[entries_start + 24..entries_start + 28].try_into().unwrap()) as usize;

        let gm_start = mp_endian_offset + gm_rel_offset;
        assert_eq!(gm_start, primary_size);
        assert_eq!(gm_start + gm_size, data.len());

        let primary_slice = &data[..primary_size];
        let gm_slice = &data[gm_start..gm_start + gm_size];

        // 2. 逐段遍历主图与增益图标记，严格核验 ICC_PROFILE / ISO 21496-1 / MPF / XMP 完整合规
        let primary_segs = walk_jpeg_segments(primary_slice);
        let icc_payload = primary_segs
            .iter()
            .find(|(m, p)| *m == 0xE2 && p.starts_with(ICC_PROFILE_APP2_HEADER))
            .map(|(_, p)| &p[ICC_PROFILE_APP2_HEADER.len()..])
            .expect("主图缺少 APP2 ICC_PROFILE sRGB 段");
        let icc_size = u32::from_be_bytes(icc_payload[0..4].try_into().unwrap()) as usize;
        assert_eq!(icc_size, icc_payload.len());
        assert_eq!(&icc_payload[36..40], b"acsp");
        let tag_count = u32::from_be_bytes(icc_payload[128..132].try_into().unwrap()) as usize;
        assert_eq!(tag_count, 9);
        for t in 0..tag_count {
            let entry = &icc_payload[132 + t * 12..132 + (t + 1) * 12];
            let off = u32::from_be_bytes(entry[4..8].try_into().unwrap()) as usize;
            let sz = u32::from_be_bytes(entry[8..12].try_into().unwrap()) as usize;
            assert!(off + sz <= icc_payload.len());
        }

        let primary_iso = primary_segs
            .iter()
            .find(|(m, p)| *m == 0xE2 && p.starts_with(ISO_21496_1_URN))
            .map(|(_, p)| &p[ISO_21496_1_URN.len()..])
            .expect("主图缺少 APP2 ISO 21496-1 版本头");
        assert_eq!(primary_iso, &[0, 0, 0, 0]);

        let gm_segs = walk_jpeg_segments(gm_slice);
        let gm_iso = gm_segs
            .iter()
            .find(|(m, p)| *m == 0xE2 && p.starts_with(ISO_21496_1_URN))
            .map(|(_, p)| &p[ISO_21496_1_URN.len()..])
            .expect("增益图缺少 APP2 ISO 21496-1 二进制元数据段");
        assert_eq!(gm_iso.len(), 61);
        assert_eq!(u16::from_be_bytes([gm_iso[0], gm_iso[1]]), 0);
        assert_eq!(u16::from_be_bytes([gm_iso[2], gm_iso[3]]), 0);
        assert_eq!(gm_iso[4], 0x40); // single-channel + use_base_colour_space

        // 3. 验证主图 GContainer XMP 和增益图 hdrgm XMP 与 ISO 二进制参数一致
        let primary_str = String::from_utf8_lossy(primary_slice);
        assert!(primary_str.contains("<Container:Item Item:Semantic=\"Primary\""));
        assert!(primary_str.contains(&format!("Item:Length=\"{}\"", gm_size)));
        assert!(!primary_str.contains("hdrgm:OffsetSDR"));

        let gm_str = String::from_utf8_lossy(gm_slice);
        assert!(gm_str.contains("hdrgm:OffsetSDR=\"0.015625\""));
        assert!(gm_str.contains("hdrgm:OffsetHDR=\"0.015625\""));
        assert!(gm_str.contains("hdrgm:BaseRenditionIsHDR=\"False\""));

        let parse_attr = |attr: &str| -> f32 {
            let pat = format!("{attr}=\"");
            let idx = gm_str.find(&pat).unwrap() + pat.len();
            let end = gm_str[idx..].find('"').unwrap() + idx;
            gm_str[idx..end].parse::<f32>().unwrap()
        };
        let g_min = parse_attr("hdrgm:GainMapMin");
        let g_max = parse_attr("hdrgm:GainMapMax");

        let iso_alt_headroom = u32::from_be_bytes(gm_iso[13..17].try_into().unwrap()) as f32
            / u32::from_be_bytes(gm_iso[17..21].try_into().unwrap()) as f32;
        let iso_min = i32::from_be_bytes(gm_iso[21..25].try_into().unwrap()) as f32
            / u32::from_be_bytes(gm_iso[25..29].try_into().unwrap()) as f32;
        let iso_max = i32::from_be_bytes(gm_iso[29..33].try_into().unwrap()) as f32
            / u32::from_be_bytes(gm_iso[33..37].try_into().unwrap()) as f32;
        assert!((iso_alt_headroom - g_max).abs() < 1e-4);
        assert!((iso_min - g_min).abs() < 1e-4);
        assert!((iso_max - g_max).abs() < 1e-4);

        // 4. 验证主图与增益图均可被独立标准 JPEG 解码
        let base_img = image::load_from_memory(primary_slice).unwrap().to_rgb8();
        let gm_img = image::load_from_memory(gm_slice).unwrap().to_luma8();
        assert_eq!(base_img.dimensions(), (8, 8));
        assert_eq!(gm_img.dimensions(), (4, 4));

        // 5. 数学反算 HDR 亮度重构精度 (输入归一化 HDR = [2.0, 1.0, 1.0], Y_hdr = 1.2126)
        let gm_val = gm_img.get_pixel(1, 1)[0] as f32 / 255.0;
        let log_gain = g_min + gm_val * (g_max - g_min);

        let p = base_img.get_pixel(2, 2);
        let y_sdr = 0.2126 * srgb_to_linear(p[0] as f32 / 255.0)
            + 0.7152 * srgb_to_linear(p[1] as f32 / 255.0)
            + 0.0722 * srgb_to_linear(p[2] as f32 / 255.0);
        let y_hdr_reconstructed = (y_sdr + OFFSET_SDR) * 2.0f32.powf(log_gain) - OFFSET_HDR;
        let expected_y_hdr = 0.2126 * 2.0 + 0.7152 * 1.0 + 0.0722 * 1.0;
        assert!(
            (y_hdr_reconstructed - expected_y_hdr).abs() < 0.08,
            "reconstructed {y_hdr_reconstructed} vs expected {expected_y_hdr}, linear_to_srgb sanity {}",
            linear_to_srgb(0.5)
        );
    }

    #[test]
    fn test_ultra_hdr_outlier_robustness() {
        // 32x32 FP16 帧（gm=16x16=256像素），正常高光 4.0（2.0x）中掺杂 1 颗极端 10000.0 坏点，应过滤离群值
        let width = 32usize;
        let height = 32usize;
        let val_4_0 = f32_to_f16_bits(4.0);
        let val_10000 = f32_to_f16_bits(10000.0);
        let mut fp16_data = Vec::with_capacity(width * height * 8);
        for i in 0..(width * height) {
            let v = if i == 0 { val_10000 } else { val_4_0 };
            for _ in 0..4 {
                fp16_data.extend_from_slice(&v.to_le_bytes());
            }
        }
        let frame = RawCapturedFrame {
            width,
            height,
            format: ScreenColorFormat::HdrScRgbFp16,
            row_pitch: width * 8,
            sdr_white_scale: 2.0,
            data: fp16_data,
        };
        let out = UltraHdrPipeline.process(&frame, 90).unwrap();
        let data_str = String::from_utf8_lossy(&out.primary.data);
        let pat = "hdrgm:GainMapMax=\"";
        let idx = data_str.rfind(pat).unwrap() + pat.len();
        let end = data_str[idx..].find('"').unwrap() + idx;
        let g_max: f32 = data_str[idx..end].parse().unwrap();
        assert!(g_max < 2.0, "单个离群坏点不应将 GainMapMax 拉爆到 6.0，实际={g_max}");
    }
}
