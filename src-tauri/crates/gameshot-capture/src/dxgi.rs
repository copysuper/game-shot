//! DXGI Desktop Duplication API (DDA) 显存直取引擎

use crate::model::{RawCapturedFrame, ScreenColorFormat};
use std::time::{Duration, Instant};
use tracing::{debug, info};
use windows::core::{w, Interface};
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
use windows::Win32::System::StationsAndDesktops::{
    OpenDesktopW, SetThreadDesktop, DESKTOP_CONTROL_FLAGS,
};

pub struct DxgiCapturer {
    _device: ID3D11Device,
    context: ID3D11DeviceContext,
    duplication: IDXGIOutputDuplication,
    staging_texture: ID3D11Texture2D,
    pub width: usize,
    pub height: usize,
    pub format: ScreenColorFormat,
}

impl DxgiCapturer {
    /// 初始化 DXGI DDA 截屏引擎
    ///
    /// 自动绑定 Windows 物理交互桌面，自适应匹配主显示器独立显卡
    pub fn new() -> Result<Self, String> {
        unsafe {
            // 1. 挂载物理桌面，规避 Windows 隔离桌面的 0x80070005 权限阻碍
            if let Ok(h_desk) = OpenDesktopW(w!("Default"), DESKTOP_CONTROL_FLAGS(0), false, 0x01FF) {
                if !h_desk.is_invalid() {
                    let _ = SetThreadDesktop(h_desk);
                    debug!("🪟 [DxgiCapturer] 线程已绑定至物理交互桌面 [Default]");
                }
            }

            // 2. 枚举适配器并查找拥有活动桌面的显卡
            let factory: IDXGIFactory1 = CreateDXGIFactory1().map_err(|e| format!("CreateDXGIFactory1 失败: {:?}", e))?;
            let mut target_adapter: Option<IDXGIAdapter1> = None;
            let mut target_output: Option<IDXGIOutput> = None;

            let mut adapter_idx = 0;
            while let Ok(adapter) = factory.EnumAdapters1(adapter_idx) {
                adapter_idx += 1;
                let desc = adapter.GetDesc1().unwrap_or_default();
                let name = String::from_utf16_lossy(&desc.Description);

                let mut out_idx = 0;
                while let Ok(out) = adapter.EnumOutputs(out_idx) {
                    out_idx += 1;
                    let out_desc = match out.GetDesc() {
                        Ok(d) => d,
                        Err(_) => continue,
                    };
                    if out_desc.AttachedToDesktop.as_bool() {
                        info!(
                            "🖥️ [DxgiCapturer] 发现主桌面显示器: 设备={:?}, 显卡={}",
                            String::from_utf16_lossy(&out_desc.DeviceName),
                            name.trim_matches(char::from(0))
                        );
                        target_adapter = Some(adapter);
                        target_output = Some(out);
                        break;
                    }
                }
                if target_output.is_some() {
                    break;
                }
            }

            let adapter = target_adapter.ok_or_else(|| "未能找到驱动主显示器的显卡适配器".to_string())?;
            let output = target_output.ok_or_else(|| "未能找到活跃桌面输出".to_string())?;

            // 3. 创建 D3D11 设备与上下文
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
            )
            .map_err(|e| format!("D3D11CreateDevice 失败: {:?}", e))?;

            let device = d3d_device.ok_or_else(|| "D3D11 设备指针为空".to_string())?;
            let context = d3d_context.ok_or_else(|| "D3D11 上下文指针为空".to_string())?;

            // 4. 协商 DDA 捕获 (优先协商 FP16 scRGB，回退 B8G8R8A8_UNORM)
            let mut dupl: Option<IDXGIOutputDuplication> = None;
            let output5_res: Result<IDXGIOutput5, _> = output.cast();

            if let Ok(output5) = output5_res {
                let supported_formats = [DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_B8G8R8A8_UNORM];
                if let Ok(d) = output5.DuplicateOutput1(&device, 0, &supported_formats) {
                    dupl = Some(d);
                }
            }

            if dupl.is_none() {
                let output1: IDXGIOutput1 = output.cast().map_err(|e| format!("Cast IDXGIOutput1 失败: {:?}", e))?;
                let d = output1.DuplicateOutput(&device).map_err(|e| format!("DuplicateOutput 失败: {:?}", e))?;
                dupl = Some(d);
            }

            let duplication = dupl.ok_or_else(|| "未能创建 IDXGIOutputDuplication".to_string())?;

            // 5. 探针初次获取一帧以确定真实分辨率与色彩格式
            let mut frame_info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut desktop_res = None;

            for _ in 0..15 {
                let res = duplication.AcquireNextFrame(100, &mut frame_info, &mut desktop_res);
                if res.is_ok() && desktop_res.is_some() {
                    break;
                }
                if res.is_ok() {
                    let _ = duplication.ReleaseFrame();
                }
                std::thread::sleep(Duration::from_millis(16));
            }

            let resource = desktop_res.ok_or_else(|| "初始化探针未能捕获到显存帧".to_string())?;
            let tex: ID3D11Texture2D = resource.cast().map_err(|e| format!("Cast ID3D11Texture2D 失败: {:?}", e))?;
            let mut tex_desc = D3D11_TEXTURE2D_DESC::default();
            tex.GetDesc(&mut tex_desc);

            let width = tex_desc.Width as usize;
            let height = tex_desc.Height as usize;
            let is_fp16 = tex_desc.Format == DXGI_FORMAT_R16G16B16A16_FLOAT;
            let color_format = if is_fp16 {
                ScreenColorFormat::HdrScRgbFp16
            } else {
                ScreenColorFormat::SdrBgra8
            };

            // 6. 预分配暂存纹理 (Staging Texture)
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

            let mut staging_texture = None;
            device
                .CreateTexture2D(&staging_desc, None, Some(&mut staging_texture))
                .map_err(|e| format!("创建 Staging Texture 失败: {:?}", e))?;

            let staging_texture = staging_texture.ok_or_else(|| "Staging Texture 指针为空".to_string())?;

            // 立即将探针帧存入暂存纹理，确保持续可用
            context.CopyResource(&staging_texture, &tex);
            let _ = duplication.ReleaseFrame();

            info!(
                "✅ [DxgiCapturer] DDA 初始化成功: 分辨率={}x{}, 格式={:?}, 显存帧已就绪",
                width, height, color_format
            );

            Ok(Self {
                _device: device,
                context,
                duplication,
                staging_texture,
                width,
                height,
                format: color_format,
            })
        }
    }

    /// 执行一次显存直取截图
    ///
    /// 前台在 GPU 内仅耗时 < 0.4ms 完成显存克隆，立即释放游戏画面
    pub fn capture_frame(&mut self) -> Result<RawCapturedFrame, String> {
        unsafe {
            let t_start = Instant::now();

            // 确保当前调用线程绑定至物理交互桌面
            if let Ok(h_desk) = OpenDesktopW(w!("Default"), DESKTOP_CONTROL_FLAGS(0), false, 0x01FF) {
                if !h_desk.is_invalid() {
                    let _ = SetThreadDesktop(h_desk);
                }
            }

            let mut frame_info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut desktop_resource = None;

            // 循环尝试获取有实际画面的新帧
            for _ in 0..10 {
                let res = self.duplication.AcquireNextFrame(30, &mut frame_info, &mut desktop_resource);
                if res.is_ok() && desktop_resource.is_some() {
                    break;
                }
                if res.is_ok() {
                    let _ = self.duplication.ReleaseFrame();
                }
                std::thread::sleep(Duration::from_millis(5));
            }

            // 若有新帧，则更新至暂存纹理；若桌面完全静态未发生重绘，则无缝复用暂存纹理最新画面
            if let Some(resource) = desktop_resource {
                if let Ok(desktop_texture) = resource.cast::<ID3D11Texture2D>() {
                    self.context.CopyResource(&self.staging_texture, &desktop_texture);
                }
                let _ = self.duplication.ReleaseFrame();
            } else {
                debug!("⚡ [DxgiCapturer] 屏幕处于静态无刷新状态，复用当前显存最新帧缓存");
            }

            debug!("⚡ [DxgiCapturer] GPU 表面获取与显存拷贝完成，耗时: {:.2} ms", t_start.elapsed().as_secs_f64() * 1000.0);

            // 映射到 CPU 内存页并搬运数据
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context
                .Map(&self.staging_texture, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                .map_err(|e| format!("Map Staging Texture 失败: {:?}", e))?;

            let row_pitch = mapped.RowPitch as usize;
            let total_bytes = row_pitch * self.height;
            let src_slice = std::slice::from_raw_parts(mapped.pData as *const u8, total_bytes);
            let buffer = src_slice.to_vec();

            self.context.Unmap(&self.staging_texture, 0);

            Ok(RawCapturedFrame {
                width: self.width,
                height: self.height,
                format: self.format,
                row_pitch,
                data: buffer,
            })
        }
    }
}
