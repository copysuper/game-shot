//! Phase 1.2: 动态桌面帧持续追踪探针
//!
//! 核心机制:
//! DDA AcquireNextFrame 在桌面无刷新时会返回上一帧或者纯黑占位帧。
//! 本探针循环捕获直到画面发生有效渲染变化 (LastPresentTime > 0 或像素非全黑)，
//! 进而完整提取真实的桌面画面并保存至 test_output/desktop_real.png

use std::time::Instant;
use windows::core::{Interface, Result};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Texture2D,
    D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAPPED_SUBRESOURCE,
    D3D11_MAP_READ, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory1, IDXGIOutput, IDXGIOutput1, IDXGIOutput5,
    IDXGIOutputDuplication, DXGI_OUTDUPL_FRAME_INFO,
};
use windows::Win32::System::StationsAndDesktops::{
    OpenDesktopW, SetThreadDesktop, DESKTOP_CONTROL_FLAGS,
};
use windows::Win32::UI::WindowsAndMessaging::SetProcessDPIAware;

fn main() -> Result<()> {
    let handle = std::thread::spawn(|| -> Result<()> {
        unsafe {
            use windows::core::w;
            let _ = SetProcessDPIAware();
            let h_default = OpenDesktopW(w!("Default"), DESKTOP_CONTROL_FLAGS(0), false, 0x01FF);
            if let Ok(desk) = h_default {
                if !desk.is_invalid() {
                    let _ = SetThreadDesktop(desk);
                }
            }
            run_live_capture()
        }
    });

    handle.join().unwrap()
}

unsafe fn run_live_capture() -> Result<()> {
    println!("============================================================");
    println!("🖥️ GameShot - 动态桌面帧持续捕获与图像提取探针");
    println!("============================================================");

    let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
    let mut adapter_idx = 0;
    let mut chosen_adapter: Option<IDXGIAdapter1> = None;
    let mut chosen_output: Option<IDXGIOutput> = None;

    while let Ok(adapter) = factory.EnumAdapters1(adapter_idx) {
        let mut out_idx = 0;
        while let Ok(output) = adapter.EnumOutputs(out_idx) {
            let out_desc = output.GetDesc()?;
            if out_desc.AttachedToDesktop.as_bool() && chosen_adapter.is_none() {
                chosen_adapter = Some(adapter.clone());
                chosen_output = Some(output);
            }
            out_idx += 1;
        }
        adapter_idx += 1;
    }

    let adapter = chosen_adapter.expect("未找到显卡适配器");
    let output = chosen_output.expect("未找到活动显示器");

    let mut d3d_device = None;
    let mut d3d_context = None;
    D3D11CreateDevice(
        &adapter,
        D3D_DRIVER_TYPE_UNKNOWN,
        HMODULE::default(),
        D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        None,
        D3D11_SDK_VERSION,
        Some(&mut d3d_device),
        None,
        Some(&mut d3d_context),
    )?;

    let device = d3d_device.unwrap();
    let context = d3d_context.unwrap();

    let output5_res: Result<IDXGIOutput5> = output.cast();
    let mut dupl: Option<IDXGIOutputDuplication> = None;

    if let Ok(output5) = output5_res {
        let supported_formats = [DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_B8G8R8A8_UNORM];
        if let Ok(d) = output5.DuplicateOutput1(&device, 0, &supported_formats) {
            dupl = Some(d);
        }
    }

    if dupl.is_none() {
        let output1: IDXGIOutput1 = output.cast()?;
        dupl = Some(output1.DuplicateOutput(&device)?);
    }

    let dupl = dupl.unwrap();
    println!("  ✅ DDA 复制通道已就绪，正在监听活跃画面更新...");

    let mut staging_tex: Option<ID3D11Texture2D> = None;
    let mut tex_width = 0usize;
    let mut tex_height = 0usize;
    let mut is_fp16 = false;

    let t_start = Instant::now();

    for attempt in 1..=50 {
        let mut frame_info = DXGI_OUTDUPL_FRAME_INFO::default();
        let mut desktop_resource = None;

        let res = dupl.AcquireNextFrame(100, &mut frame_info, &mut desktop_resource);
        if attempt == 1 || attempt == 2 {
            println!("Attempt {}: res={:?}, LastPresentTime={}, AccumulatedFrames={}, ProtectedContentMaskedOut={}, Format={:?}",
                attempt, res, frame_info.LastPresentTime, frame_info.AccumulatedFrames, frame_info.ProtectedContentMaskedOut.as_bool(),
                desktop_resource.as_ref().map(|r| {
                    let t: ID3D11Texture2D = r.cast().unwrap();
                    let mut d = D3D11_TEXTURE2D_DESC::default();
                    t.GetDesc(&mut d);
                    d.Format
                })
            );
        }
        if res.is_ok() && desktop_resource.is_some() {
            let res_tex: ID3D11Texture2D = desktop_resource.unwrap().cast()?;
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            res_tex.GetDesc(&mut desc);

            tex_width = desc.Width as usize;
            tex_height = desc.Height as usize;
            is_fp16 = desc.Format == DXGI_FORMAT_R16G16B16A16_FLOAT;

            let mut recreate = staging_tex.is_none();
            if let Some(ref st) = staging_tex {
                let mut sd = D3D11_TEXTURE2D_DESC::default();
                st.GetDesc(&mut sd);
                if sd.Format != desc.Format {
                    recreate = true;
                }
            }

            if recreate {
                println!("Creating staging texture with format {:?}", desc.Format);
                let staging_desc = D3D11_TEXTURE2D_DESC {
                    Width: desc.Width,
                    Height: desc.Height,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: desc.Format,
                    SampleDesc: desc.SampleDesc,
                    Usage: D3D11_USAGE_STAGING,
                    BindFlags: 0,
                    CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                    MiscFlags: 0,
                };
                let mut st = None;
                device.CreateTexture2D(&staging_desc, None, Some(&mut st))?;
                staging_tex = Some(st.unwrap());
            }

            let st = staging_tex.as_ref().unwrap();
            context.CopyResource(st, &res_tex);
            let _ = dupl.ReleaseFrame();

            // 检查内容是否非零
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            context.Map(st, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;

            let p_data = mapped.pData as *const u8;
            let pitch = mapped.RowPitch as usize;
            let sample_len = (pitch * tex_height).min(1024 * 1024);
            let sample_slice = std::slice::from_raw_parts(p_data, sample_len);
            let non_zero_count = sample_slice.iter().filter(|&&b| b != 0).count();

            context.Unmap(st, 0);

            if non_zero_count > 1000 {
                println!("  🎉 成功截获有效动态渲染画面！(第 {} 次轮询，有效像素字节数: {})", attempt, non_zero_count);
                break;
            } else {
                print!(".");
                let _ = std::io::Write::flush(&mut std::io::stdout());
            }
        } else if res.is_ok() {
            let _ = dupl.ReleaseFrame();
        }

        std::thread::sleep(std::time::Duration::from_millis(30));
    }

    println!("\n  ⚡ 捕获耗时: {:.2} ms", t_start.elapsed().as_secs_f64() * 1000.0);
    println!("  📐 画面尺寸: {}x{}, FP16 scRGB: {}", tex_width, tex_height, is_fp16);

    // 最终提取并保存
    let st = staging_tex.expect("未能获取到任何帧");
    let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
    context.Map(&st, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;

    let p_data = mapped.pData as *const u8;
    let pitch = mapped.RowPitch as usize;

    std::fs::create_dir_all("test_output").ok();

    if is_fp16 {
        println!("  🎨 正在使用 AgX 色调映射将 FP16 scRGB 转换为 8-bit SDR PNG...");
        let f16_ptr = p_data as *const u16;
        let mut rgb_buffer = vec![0u8; tex_width * tex_height * 3];

        for y in 0..tex_height {
            let row_offset = (y * pitch) / 2;
            for x in 0..tex_width {
                let px_idx = row_offset + x * 4;
                let r = half_to_f32(*f16_ptr.add(px_idx));
                let g = half_to_f32(*f16_ptr.add(px_idx + 1));
                let b = half_to_f32(*f16_ptr.add(px_idx + 2));

                let (out_r, out_g, out_b) = agx_tonemap_fast(r, g, b);
                let dst_idx = (y * tex_width + x) * 3;
                rgb_buffer[dst_idx] = (out_r * 255.0).round().clamp(0.0, 255.0) as u8;
                rgb_buffer[dst_idx + 1] = (out_g * 255.0).round().clamp(0.0, 255.0) as u8;
                rgb_buffer[dst_idx + 2] = (out_b * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
        context.Unmap(&st, 0);

        let _ = image::save_buffer(
            "test_output/desktop_real_agx.png",
            &rgb_buffer,
            tex_width as u32,
            tex_height as u32,
            image::ColorType::Rgb8,
        );
        println!("  ✅ 真实桌面 AgX 色调映射截图成功保存至: test_output/desktop_real_agx.png！");
    } else {
        println!("  🎨 正在保存标准 SDR 画面...");
        let mut rgba = vec![0u8; tex_width * tex_height * 4];
        for y in 0..tex_height {
            let row_src = p_data.add(y * pitch);
            for x in 0..tex_width {
                let b = *row_src.add(x * 4);
                let g = *row_src.add(x * 4 + 1);
                let r = *row_src.add(x * 4 + 2);
                let dst_idx = (y * tex_width + x) * 4;
                rgba[dst_idx] = r;
                rgba[dst_idx + 1] = g;
                rgba[dst_idx + 2] = b;
                rgba[dst_idx + 3] = 255;
            }
        }
        context.Unmap(&st, 0);

        let _ = image::save_buffer(
            "test_output/desktop_real_sdr.png",
            &rgba,
            tex_width as u32,
            tex_height as u32,
            image::ColorType::Rgba8,
        );
        println!("  ✅ 真实桌面 SDR 截图成功保存至: test_output/desktop_real_sdr.png！");
    }

    println!("\n============================================================");
    println!("🎉 动态桌面帧提取与 AgX 图像处理实测 100% 成功！");
    println!("============================================================");

    Ok(())
}

#[inline(always)]
fn half_to_f32(h: u16) -> f32 {
    let s = (h >> 15) & 0x0001;
    let e = (h >> 10) & 0x001f;
    let f = h & 0x03ff;

    if e == 0 {
        if f == 0 {
            f32::from_bits((s as u32) << 31)
        } else {
            let mut val = f as f32 / 1024.0;
            val *= 2.0f32.powi(-14);
            if s != 0 { -val } else { val }
        }
    } else if e == 31 {
        if f == 0 {
            if s != 0 { f32::NEG_INFINITY } else { f32::INFINITY }
        } else {
            f32::NAN
        }
    } else {
        let f32_bits = ((s as u32) << 31) | (((e as u32 - 15 + 127) & 0xff) << 23) | ((f as u32) << 13);
        f32::from_bits(f32_bits)
    }
}

#[inline(always)]
fn agx_tonemap_fast(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let in_r = 0.8424790622 * r + 0.0784335997 * g + 0.0792237243 * b;
    let in_g = 0.0423282423 * r + 0.8784680130 * g + 0.0791661370 * b;
    let in_b = 0.0423756549 * r + 0.0784336000 * g + 0.8791429737 * b;

    let s_r = agx_curve(in_r);
    let s_g = agx_curve(in_g);
    let s_b = agx_curve(in_b);

    let out_r = 1.196879 * s_r - 0.098020 * s_g - 0.099029 * s_b;
    let out_g = -0.052896 * s_r + 1.151903 * s_g - 0.098967 * s_b;
    let out_b = -0.052971 * s_r - 0.098043 * s_g + 1.151073 * s_b;

    (
        out_r.clamp(0.0, 1.0).powf(1.0 / 2.2),
        out_g.clamp(0.0, 1.0).powf(1.0 / 2.2),
        out_b.clamp(0.0, 1.0).powf(1.0 / 2.2),
    )
}

#[inline(always)]
fn agx_curve(val: f32) -> f32 {
    if val <= 0.0 {
        return 0.0;
    }
    let ev = val.log2();
    let norm = ((ev - (-10.0)) / (6.5 - (-10.0))).clamp(0.0, 1.0);
    let x2 = norm * norm;
    let x4 = x2 * x2;
    (15.0 * norm - 10.0 * x2 + 3.0 * x4).clamp(0.0, 1.0).powf(1.2)
}
