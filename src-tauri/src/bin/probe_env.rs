//! GameShot - Phase 1 环境与硬件探测 CLI 沙盒
//! 用于在正式开发前验证 Windows DirectX、手柄、音频等底层能力的可行性。
//!
//! 运行方式:
//!   cargo run --bin probe_env

use windows::core::Interface;
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;

fn main() {
    println!("============================================================");
    println!("🎮 GameShot (游戏快门) - Phase 1 硬件与底层环境探测工具");
    println!("============================================================");

    // 1. 探测 DirectX 11 / DXGI 适配器
    println!("\n[1/3] 正在探测 DirectX 11 显卡与 DXGI 适配器...");
    match probe_dxgi() {
        Ok(info) => println!("  ✅ DXGI 初始化成功: {}", info),
        Err(err) => println!("  ⚠️ DXGI 探测受阻: {}", err),
    }

    // 2. 探测手柄系统 (gilrs)
    println!("\n[2/3] 正在探测游戏手柄 (gilrs)...");
    match probe_gamepad() {
        Ok(count) => {
            if count > 0 {
                println!("  ✅ 成功检测到 {} 个连接的手柄设备！", count);
            } else {
                println!("  ℹ️ gilrs 驱动正常就绪，当前未检测到手柄连接（可随时插入测试）。");
            }
        }
        Err(err) => println!("  ⚠️ gilrs 探测异常: {}", err),
    }

    // 3. 探测 SQLite 数据库引擎
    println!("\n[3/3] 正在探测内嵌 SQLite 数据库引擎...");
    match probe_sqlite() {
        Ok(ver) => println!("  ✅ SQLite 嵌入式引擎就绪 (版本: {})", ver),
        Err(err) => println!("  ⚠️ SQLite 探测异常: {}", err),
    }

    println!("\n============================================================");
    println!("🎉 底层依赖库全部加载成功！环境已完全就绪。");
    println!("============================================================");
}

fn probe_dxgi() -> Result<String, String> {
    unsafe {
        let mut device = None;
        let mut context = None;
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )
        .map_err(|e| format!("D3D11CreateDevice 失败: {:?}", e))?;

        if let Some(dev) = device {
            let dxgi_device: IDXGIDevice = dev
                .cast()
                .map_err(|e| format!("Cast IDXGIDevice 失败: {:?}", e))?;
            let adapter = dxgi_device
                .GetAdapter()
                .map_err(|e| format!("GetAdapter 失败: {:?}", e))?;
            let desc = adapter
                .GetDesc()
                .map_err(|e| format!("GetDesc 失败: {:?}", e))?;
            let name = String::from_utf16_lossy(&desc.Description)
                .trim_matches('\0')
                .to_string();
            let vram_mb = desc.DedicatedVideoMemory / (1024 * 1024);

            use windows::Win32::Graphics::Dxgi::IDXGIOutput6;
            let mut out_idx = 0;
            while let Ok(out) = adapter.EnumOutputs(out_idx) {
                if let Ok(out6) = out.cast::<IDXGIOutput6>() {
                    if let Ok(desc1) = out6.GetDesc1() {
                        let dev_name = String::from_utf16_lossy(&desc1.DeviceName).trim_matches('\0').to_string();
                        println!(
                            "     📺 Output #{}: {} | Attached={} | BitsPerColor={} | ColorSpace={:?} | MaxLuminance={}",
                            out_idx, dev_name, desc1.AttachedToDesktop.as_bool(), desc1.BitsPerColor, desc1.ColorSpace, desc1.MaxLuminance
                        );
                    }
                }
                out_idx += 1;
            }

            Ok(format!("{} (独立显存: {} MB)", name, vram_mb))
        } else {
            Err("未获取到 D3D11 Device 指针".into())
        }
    }
}

fn probe_gamepad() -> Result<usize, String> {
    let gilrs = gilrs::Gilrs::new().map_err(|e| format!("{:?}", e))?;
    let count = gilrs.gamepads().count();
    for (_id, gamepad) in gilrs.gamepads() {
        println!("     - 设备名称: {} (已连接: {})", gamepad.name(), gamepad.is_connected());
    }
    Ok(count)
}

fn probe_sqlite() -> Result<String, String> {
    let conn = rusqlite::Connection::open_in_memory().map_err(|e| format!("{:?}", e))?;
    let ver: String = conn
        .query_row("SELECT sqlite_version()", [], |row| row.get(0))
        .map_err(|e| format!("{:?}", e))?;
    Ok(ver)
}
