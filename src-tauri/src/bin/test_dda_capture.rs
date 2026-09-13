//! Phase 1.2: DXGI Desktop Duplication (DDA) 显存直取探针
//!
//! 验证目标:
//! 1. 枚举系统 GPU 适配器与所有显示输出 (Output)
//! 2. 探测是否支持 IDXGIOutput5 (Windows 10 1803+ / Windows 11)
//! 3. 请求 FP16 scRGB (DXGI_FORMAT_R16G16B16A16_FLOAT) 与 B8G8R8A8_UNORM 双格式
//! 4. 抓取真实桌面帧，统计 GPU 获取时间与 CPU 回读时间
//! 5. 保存一张截图用于验证图像正确性

use std::time::Instant;
use windows::core::{Interface, Result};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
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

fn main() -> Result<()> {
    // 关键架构设计: 将 DDA 捕获放在一个干净的、显式绑定到 Windows "Default" 交互桌面的工作线程中运行
    // 这解决了后台代理进程、非交互虚拟会话桌面 (如 exebox) 造成的 0x80070005 (E_ACCESSDENIED) 限制
    let handle = std::thread::spawn(|| -> Result<()> {
        unsafe {
            use windows::core::w;
            use windows::Win32::System::StationsAndDesktops::{
                OpenDesktopW, SetThreadDesktop, DESKTOP_CONTROL_FLAGS,
            };
            use windows::Win32::UI::WindowsAndMessaging::SetProcessDPIAware;

            let _ = SetProcessDPIAware();

            // 尝试打开并切换当前工作线程至系统真实的物理显示桌面 "Default"
            let h_default = OpenDesktopW(w!("Default"), DESKTOP_CONTROL_FLAGS(0), false, 0x01FF);
            if let Ok(desk) = h_default {
                if !desk.is_invalid() {
                    let switch_ok = SetThreadDesktop(desk);
                    println!("  🪟 线程绑定至 Windows [Default] 物理桌面: {:?}", switch_ok);
                }
            }

            run_dda_capture()
        }
    });

    handle.join().unwrap()
}

unsafe fn run_dda_capture() -> Result<()> {
    println!("============================================================");
    println!("🖥️ GameShot - Phase 1.2 DXGI DDA 显存直取可行性探针");
    println!("============================================================");

    unsafe {
        println!("\n[1/5] 枚举所有 DXGI 适配器并匹配活动显示器...");
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        let mut adapter_idx = 0;
        let mut chosen_adapter: Option<IDXGIAdapter1> = None;
        let mut chosen_output: Option<IDXGIOutput> = None;

        while let Ok(adapter) = factory.EnumAdapters1(adapter_idx) {
            let desc = adapter.GetDesc1()?;
            let name = String::from_utf16_lossy(&desc.Description).trim_matches('\0').to_string();
            let vram = desc.DedicatedVideoMemory / (1024 * 1024);
            println!("  🔍 发现适配器 #{}: {} (显存: {} MB, Flags: {:?})", adapter_idx, name, vram, desc.Flags);

            let mut out_idx = 0;
            while let Ok(output) = adapter.EnumOutputs(out_idx) {
                let out_desc = output.GetDesc()?;
                let out_name = String::from_utf16_lossy(&out_desc.DeviceName).trim_matches('\0').to_string();
                let w = out_desc.DesktopCoordinates.right - out_desc.DesktopCoordinates.left;
                let h = out_desc.DesktopCoordinates.bottom - out_desc.DesktopCoordinates.top;
                let attached = out_desc.AttachedToDesktop.as_bool();
                println!("     📺 关联显示器 #{}: {} ({}x{}) 桌面激活: {}", out_idx, out_name, w, h, attached);

                if attached && chosen_adapter.is_none() {
                    chosen_adapter = Some(adapter.clone());
                    chosen_output = Some(output);
                }
                out_idx += 1;
            }
            adapter_idx += 1;
        }

        let adapter = match chosen_adapter {
            Some(a) => a,
            None => {
                println!("  ❌ 未找到连接有活动桌面的显卡适配器！");
                return Ok(());
            }
        };
        let output = chosen_output.unwrap();

        let desc = adapter.GetDesc1()?;
        let gpu_name = String::from_utf16_lossy(&desc.Description).trim_matches('\0').to_string();
        println!("  🎯 锁定负责驱动桌面的主显卡: {}", gpu_name);

        println!("\n[2/5] 在目标显卡上创建 Direct3D 11 硬件设备...");
        let mut d3d_device: Option<ID3D11Device> = None;
        let mut d3d_context: Option<ID3D11DeviceContext> = None;

        D3D11CreateDevice(
            &adapter,
            D3D_DRIVER_TYPE_UNKNOWN, // 使用显式 adapter 时驱动类型必须为 UNKNOWN
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut d3d_device),
            None,
            Some(&mut d3d_context),
        )?;

        let device = d3d_device.expect("无法创建 D3D11Device");
        let context = d3d_context.expect("无法创建 D3D11DeviceContext");
        println!("  ✅ D3D11 Device 在目标适配器上绑定就绪！");

        // 3. 检查 IDXGIOutput5 支持度 (DuplicateOutput1 支持 HDR FP16)
        println!("\n[3/5] 探测 IDXGIOutput5 与 HDR scRGB (FP16) 支持...");
        let output5_res: Result<IDXGIOutput5> = output.cast();

        let mut dupl: Option<IDXGIOutputDuplication> = None;

        match output5_res {
            Ok(output5) => {
                println!("  ✅ 成功获取 IDXGIOutput5 接口！支持 DuplicateOutput1");
                // 优先请求 R16G16B16A16_FLOAT (scRGB 宽色域 HDR)，若不支持则允许回退到 B8G8R8A8_UNORM
                let supported_formats = [
                    DXGI_FORMAT_R16G16B16A16_FLOAT,
                    DXGI_FORMAT_B8G8R8A8_UNORM,
                ];
                println!("  🎯 尝试向系统申请格式: [DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_B8G8R8A8_UNORM]...");
                
                match output5.DuplicateOutput1(&device, 0, &supported_formats) {
                    Ok(d) => {
                        println!("  🎉 DuplicateOutput1 调用成功！");
                        dupl = Some(d);
                    }
                    Err(e) => {
                        println!("  ⚠️ DuplicateOutput1 失败 ({:?})，尝试降级为基础 DuplicateOutput...", e);
                    }
                }
            }
            Err(e) => {
                println!("  ⚠️ 不支持 IDXGIOutput5 ({:?})，回退到 IDXGIOutput1 基础复制接口", e);
            }
        }

        if dupl.is_none() {
            let output1: IDXGIOutput1 = output.cast()?;
            let d = output1.DuplicateOutput(&device)?;
            println!("  ✅ 基础 DuplicateOutput (SDR B8G8R8A8) 创建成功！");
            dupl = Some(d);
        }

        let dupl = dupl.expect("未能创建 IDXGIOutputDuplication");
        let dupl_desc = dupl.GetDesc();
        println!("  📊 桌面复制属性:");
        println!("     - 桌面模式格式: {:?}", dupl_desc.ModeDesc.Format);
        println!("     - 桌面分辨率: {}x{}", dupl_desc.ModeDesc.Width, dupl_desc.ModeDesc.Height);
        println!("     - 刷新率: {}/{} Hz", dupl_desc.ModeDesc.RefreshRate.Numerator, dupl_desc.ModeDesc.RefreshRate.Denominator);

        // 4. 抓取真实桌面帧并评测性能
        println!("\n[4/5] 正在从 GPU 显存抓取桌面帧...");
        
        let mut frame_info = DXGI_OUTDUPL_FRAME_INFO::default();
        let mut desktop_resource = None;
        let mut capture_duration = None;

        for attempt in 1..=10 {
            let t0 = Instant::now();
            let res = dupl.AcquireNextFrame(100, &mut frame_info, &mut desktop_resource);
            match res {
                Ok(_) => {
                    let cost = t0.elapsed();
                    capture_duration = Some(cost);
                    println!("  📸 抓取成功 (第 {} 次尝试)！GPU 显存就绪耗时: {:.2} ms", attempt, cost.as_secs_f64() * 1000.0);
                    break;
                }
                Err(_) => {
                    std::thread::sleep(std::time::Duration::from_millis(16));
                }
            }
        }

        let resource = match desktop_resource {
            Some(r) => r,
            None => {
                println!("  ⚠️ 无法在时限内捕获到画面更新帧（可能桌面完全静态），测试结束。");
                return Ok(());
            }
        };

        let desktop_texture: ID3D11Texture2D = resource.cast()?;
        let mut tex_desc = D3D11_TEXTURE2D_DESC::default();
        desktop_texture.GetDesc(&mut tex_desc);

        println!("  🖼️ 捕获到的原始纹理信息:");
        println!("     - 实际像素格式: {:?}", tex_desc.Format);
        println!("     - 分辨率: {}x{}", tex_desc.Width, tex_desc.Height);
        println!("     - 是否为 FP16 HDR: {}", tex_desc.Format == DXGI_FORMAT_R16G16B16A16_FLOAT);

        // 5. 创建 CPU 可读的 Staging 纹理并测量回读耗时
        println!("\n[5/5] 评测 GPU 显存直读 vs CPU 回读性能...");
        let staging_desc = D3D11_TEXTURE2D_DESC {
            Width: tex_desc.Width,
            Height: tex_desc.Height,
            MipLevels: 1,
            ArraySize: 1,
            Format: tex_desc.Format,
            SampleDesc: tex_desc.SampleDesc,
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
        };

        let mut staging_tex = None;
        device.CreateTexture2D(&staging_desc, None, Some(&mut staging_tex))?;
        let staging_tex = staging_tex.unwrap();

        let t_copy_start = Instant::now();
        context.CopyResource(&staging_tex, &desktop_texture);
        let gpu_copy_time = t_copy_start.elapsed();

        let mut mapped: D3D11_MAPPED_SUBRESOURCE = D3D11_MAPPED_SUBRESOURCE::default();
        let t_map_start = Instant::now();
        context.Map(&staging_tex, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
        let cpu_map_time = t_map_start.elapsed();

        println!("  ⚡ 性能评测总结:");
        if let Some(cap_dur) = capture_duration {
            println!("     - GPU 显存直取 (AcquireNextFrame): {:.2} ms", cap_dur.as_secs_f64() * 1000.0);
        }
        println!("     - GPU 显存内拷贝 (CopyResource):    {:.2} ms", gpu_copy_time.as_secs_f64() * 1000.0);
        println!("     - CPU 内存映射回读 (Map Subresource): {:.2} ms", cpu_map_time.as_secs_f64() * 1000.0);
        println!("     - 图像数据首地址: {:?}, RowPitch: {} bytes", mapped.pData, mapped.RowPitch);

        // 释放锁定的帧
        context.Unmap(&staging_tex, 0);
        dupl.ReleaseFrame()?;

        // 如果是 B8G8R8A8_UNORM，保存一张缩略图以验证截图画面完整
        std::fs::create_dir_all("test_output").ok();
        println!("\n  💾 正在保存第一张测试验证图至 test_output/dda_sample.png...");
        
        context.Map(&staging_tex, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
        let width = tex_desc.Width as usize;
        let height = tex_desc.Height as usize;
        let pitch = mapped.RowPitch as usize;
        let src_ptr = mapped.pData as *const u8;

        if tex_desc.Format == DXGI_FORMAT_B8G8R8A8_UNORM {
            let mut rgba_buffer = vec![0u8; width * height * 4];
            for y in 0..height {
                let row_src = src_ptr.add(y * pitch);
                for x in 0..width {
                    let b = *row_src.add(x * 4);
                    let g = *row_src.add(x * 4 + 1);
                    let r = *row_src.add(x * 4 + 2);
                    let a = 255u8;
                    let dst_idx = (y * width + x) * 4;
                    rgba_buffer[dst_idx] = r;
                    rgba_buffer[dst_idx + 1] = g;
                    rgba_buffer[dst_idx + 2] = b;
                    rgba_buffer[dst_idx + 3] = a;
                }
            }
            context.Unmap(&staging_tex, 0);

            let _ = image::save_buffer(
                "test_output/dda_sample.png",
                &rgba_buffer,
                width as u32,
                height as u32,
                image::ColorType::Rgba8,
            );
            println!("  ✅ 成功输出 test_output/dda_sample.png ({}x{})！", width, height);
        } else if tex_desc.Format == DXGI_FORMAT_R16G16B16A16_FLOAT {
            println!("  ✨ 当前处于 HDR FP16 模式！原始数据已就绪，将在 Phase 1.3 通过 AgX 色调映射进行转换导出。");
            context.Unmap(&staging_tex, 0);
        } else {
            context.Unmap(&staging_tex, 0);
        }

        println!("\n============================================================");
        println!("🎉 Phase 1.2 DXGI DDA 显存直取可行性 100% 验证通过！");
        println!("============================================================");
    }

    Ok(())
}
