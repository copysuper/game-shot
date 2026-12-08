//! DXGI Desktop Duplication API (DDA) 显存直取引擎

use crate::model::{DisplayInfo, RawCapturedFrame, ScreenColorFormat};
use std::time::{Duration, Instant};
use tracing::{debug, info, warn};
use windows::core::{w, Interface};
use windows::Win32::Devices::Display::{
    DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QueryDisplayConfig,
    DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL, DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
    DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO,
    DISPLAYCONFIG_SDR_WHITE_LEVEL, DISPLAYCONFIG_SOURCE_DEVICE_NAME, QDC_ONLY_ACTIVE_PATHS,
};
use windows::Win32::Foundation::{HMODULE, RECT};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Multithread, ID3D11Texture2D,
    D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAPPED_SUBRESOURCE,
    D3D11_MAP_READ, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709, DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020,
    DXGI_COLOR_SPACE_RGB_STUDIO_G2084_NONE_P2020, DXGI_COLOR_SPACE_TYPE,
    DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory1, IDXGIOutput, IDXGIOutput1, IDXGIOutput5,
    IDXGIOutput6, IDXGIOutputDuplication, DXGI_ERROR_ACCESS_LOST, DXGI_ERROR_INVALID_CALL,
    DXGI_ERROR_WAIT_TIMEOUT, DXGI_OUTDUPL_FRAME_INFO,
};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
    GetDIBits, GetMonitorInfoW, MonitorFromWindow, ReleaseDC, SelectObject, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    SRCCOPY,
};
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, OpenDesktopW, SetThreadDesktop, DESKTOP_CONTROL_FLAGS,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN,
};

/// 统一定义物理 HDR 色彩空间判定规则 (精确识别 Windows 物理开启的 HDR 模式)
#[inline]
pub fn is_hdr_color_space(color_space: DXGI_COLOR_SPACE_TYPE, bits_per_color: u32) -> bool {
    if color_space == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020
        || color_space == DXGI_COLOR_SPACE_RGB_STUDIO_G2084_NONE_P2020
    {
        return true;
    }
    // scRGB 线性模式仅当色深 > 8-bit 时为真 HDR
    color_space == DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709 && bits_per_color > 8
}

/// 将当前线程绑定至物理交互桌面并立即释放桌面句柄，避免内核对象泄漏
fn attach_default_desktop() {
    unsafe {
        if let Ok(h_desk) = OpenDesktopW(w!("Default"), DESKTOP_CONTROL_FLAGS(0), false, 0x01FF) {
            if !h_desk.is_invalid() {
                let _ = SetThreadDesktop(h_desk);
                let _ = CloseDesktop(h_desk);
            }
        }
    }
}

/// 枚举匹配指定 `HMONITOR`（若无则优先主屏 `(0, 0)`）的 DXGI 适配器与输出
fn find_adapter_and_output(
    preferred_monitor: Option<HMONITOR>,
) -> Result<(IDXGIAdapter1, IDXGIOutput, HMONITOR, String, String), String> {
    unsafe {
        let factory: IDXGIFactory1 =
            CreateDXGIFactory1().map_err(|e| format!("CreateDXGIFactory1 失败: {:?}", e))?;

        let mut fallback: Option<(IDXGIAdapter1, IDXGIOutput, HMONITOR, String, String)> = None;
        let mut adapter_idx = 0;

        while let Ok(adapter) = factory.EnumAdapters1(adapter_idx) {
            adapter_idx += 1;
            let adapter_desc = adapter.GetDesc1().unwrap_or_default();
            let gpu_name = String::from_utf16_lossy(&adapter_desc.Description)
                .trim_matches('\0')
                .to_string();

            let mut out_idx = 0;
            while let Ok(out) = adapter.EnumOutputs(out_idx) {
                out_idx += 1;
                let Ok(out_desc) = out.GetDesc() else {
                    continue;
                };
                if !out_desc.AttachedToDesktop.as_bool() {
                    continue;
                }

                let dev_name = String::from_utf16_lossy(&out_desc.DeviceName)
                    .trim_matches('\0')
                    .to_string();

                let exact_match = preferred_monitor
                    .map(|hm| out_desc.Monitor == hm)
                    .unwrap_or_else(|| {
                        out_desc.DesktopCoordinates.left == 0
                            && out_desc.DesktopCoordinates.top == 0
                    });

                if exact_match {
                    return Ok((adapter, out, out_desc.Monitor, dev_name, gpu_name));
                }

                if fallback.is_none() {
                    fallback = Some((
                        adapter.clone(),
                        out,
                        out_desc.Monitor,
                        dev_name,
                        gpu_name.clone(),
                    ));
                }
            }
        }

        fallback.ok_or_else(|| "未能找到驱动活跃桌面的显卡适配器与显示器输出".to_string())
    }
}

/// 查询 Windows 显示器 HDR SDR 白点亮度倍率 (相对于 80 nits 基准，例如 200 nits 返回 2.5)
pub fn query_monitor_sdr_white_scale(gdi_device_name: &str) -> f32 {
    unsafe {
        let mut path_count = 0u32;
        let mut mode_count = 0u32;
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count).0
            != 0
            || path_count == 0
        {
            return 1.0;
        }

        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
        if QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut path_count,
            paths.as_mut_ptr(),
            &mut mode_count,
            modes.as_mut_ptr(),
            None,
        )
        .0 != 0
        {
            return 1.0;
        }

        for path in paths.iter().take(path_count as usize) {
            let mut src_name = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                    size: std::mem::size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                    adapterId: path.sourceInfo.adapterId,
                    id: path.sourceInfo.id,
                },
                ..Default::default()
            };

            if DisplayConfigGetDeviceInfo(&mut src_name.header) != 0 {
                continue;
            }

            let view_name = String::from_utf16_lossy(&src_name.viewGdiDeviceName)
                .trim_matches('\0')
                .to_string();
            if !view_name.eq_ignore_ascii_case(gdi_device_name) {
                continue;
            }

            let mut sdr_white = DISPLAYCONFIG_SDR_WHITE_LEVEL {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL,
                    size: std::mem::size_of::<DISPLAYCONFIG_SDR_WHITE_LEVEL>() as u32,
                    adapterId: path.targetInfo.adapterId,
                    id: path.targetInfo.id,
                },
                SDRWhiteLevel: 1000,
            };

            if DisplayConfigGetDeviceInfo(&mut sdr_white.header) == 0 && sdr_white.SDRWhiteLevel > 0
            {
                return (sdr_white.SDRWhiteLevel as f32 / 1000.0).clamp(1.0, 6.0);
            }
        }

        1.0
    }
}

/// 按当前 HDR 状态向 `IDXGIOutput` 创建 DDA 桌面复制会话
unsafe fn create_duplication(
    device: &ID3D11Device,
    output: &IDXGIOutput,
    is_hdr: bool,
) -> Result<IDXGIOutputDuplication, String> {
    let supported_formats = if is_hdr {
        vec![
            DXGI_FORMAT_R16G16B16A16_FLOAT,
            DXGI_FORMAT_B8G8R8A8_UNORM,
        ]
    } else {
        vec![DXGI_FORMAT_B8G8R8A8_UNORM]
    };

    if let Ok(output5) = output.cast::<IDXGIOutput5>() {
        if let Ok(dup) = output5.DuplicateOutput1(device, 0, &supported_formats) {
            return Ok(dup);
        }
    }

    let output1: IDXGIOutput1 = output
        .cast()
        .map_err(|e| format!("Cast IDXGIOutput1 失败: {:?}", e))?;
    output1
        .DuplicateOutput(device)
        .map_err(|e| format!("DuplicateOutput 失败: {:?}", e))
}

/// 读取输出端口的当前物理 HDR 状态、宽高与色彩空间
unsafe fn probe_output_state(output: &IDXGIOutput) -> (bool, usize, usize) {
    if let Ok(output6) = output.cast::<IDXGIOutput6>() {
        if let Ok(desc1) = output6.GetDesc1() {
            let is_hdr = is_hdr_color_space(desc1.ColorSpace, desc1.BitsPerColor);
            let w = (desc1.DesktopCoordinates.right - desc1.DesktopCoordinates.left).abs() as usize;
            let h = (desc1.DesktopCoordinates.bottom - desc1.DesktopCoordinates.top).abs() as usize;
            return (is_hdr, w, h);
        }
    }
    (false, 0, 0)
}

pub struct DxgiCapturer {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    output: IDXGIOutput,
    duplication: IDXGIOutputDuplication,
    staging_texture: ID3D11Texture2D,
    staging_desc: D3D11_TEXTURE2D_DESC,
    monitor: HMONITOR,
    device_name: String,
    pub sdr_white_scale: f32,
    pub is_hdr_display: bool,
    pub width: usize,
    pub height: usize,
    pub format: ScreenColorFormat,
    has_valid_frame: bool,
}

unsafe impl Send for DxgiCapturer {}

impl DxgiCapturer {
    /// 初始化主显示器的 DXGI DDA 截屏引擎
    pub fn new() -> Result<Self, String> {
        let fg_monitor = unsafe {
            let fg = GetForegroundWindow();
            if !fg.is_invalid() {
                Some(MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST))
            } else {
                None
            }
        };
        Self::for_monitor(fg_monitor)
    }

    /// 为指定物理显示器初始化 DXGI DDA 截屏引擎
    pub fn for_monitor(preferred_monitor: Option<HMONITOR>) -> Result<Self, String> {
        attach_default_desktop();

        unsafe {
            let (adapter, output, monitor, device_name, gpu_name) =
                find_adapter_and_output(preferred_monitor)?;
            info!(
                "🖥️ [DxgiCapturer] 绑定显示器: 设备={}, 显卡={}",
                device_name, gpu_name
            );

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

            if let Ok(mt) = device.cast::<ID3D11Multithread>() {
                let _ = mt.SetMultithreadProtected(true);
            }

            let (is_hdr_display, _, _) = probe_output_state(&output);
            let sdr_white_scale = if is_hdr_display {
                query_monitor_sdr_white_scale(&device_name)
            } else {
                1.0
            };
            info!(
                "🖥️ [DxgiCapturer] 色彩状态: HDR={}, SDR白点倍率={:.2}x ({} nits)",
                is_hdr_display,
                sdr_white_scale,
                (sdr_white_scale * 80.0).round() as u32
            );

            let duplication = create_duplication(&device, &output, is_hdr_display)?;

            // 获取首帧非黑占位纹理以确立物理分辨率与格式
            let mut frame_info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut desktop_res = None;
            for attempt in 0..25 {
                let mut cur_res = None;
                let res = duplication.AcquireNextFrame(50, &mut frame_info, &mut cur_res);
                if res.is_ok() && cur_res.is_some() {
                    if frame_info.LastPresentTime > 0
                        || frame_info.AccumulatedFrames > 0
                        || attempt >= 10
                    {
                        desktop_res = cur_res;
                        break;
                    }
                    let _ = duplication.ReleaseFrame();
                }
                std::thread::sleep(Duration::from_millis(16));
            }

            let resource = desktop_res.ok_or_else(|| "初始化探针未能捕获到显存帧".to_string())?;
            let tex: ID3D11Texture2D = resource
                .cast()
                .map_err(|e| format!("Cast ID3D11Texture2D 失败: {:?}", e))?;
            let mut tex_desc = D3D11_TEXTURE2D_DESC::default();
            tex.GetDesc(&mut tex_desc);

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

            context.CopyResource(&staging_texture, &tex);
            let _ = duplication.ReleaseFrame();

            let width = tex_desc.Width as usize;
            let height = tex_desc.Height as usize;
            let format = if is_hdr_display && tex_desc.Format == DXGI_FORMAT_R16G16B16A16_FLOAT {
                ScreenColorFormat::HdrScRgbFp16
            } else {
                ScreenColorFormat::SdrBgra8
            };

            info!(
                "✅ [DxgiCapturer] DDA 初始化成功: {}x{}, 格式={:?}",
                width, height, format
            );

            Ok(Self {
                device,
                context,
                output,
                duplication,
                staging_texture,
                staging_desc,
                monitor,
                device_name,
                sdr_white_scale,
                is_hdr_display,
                width,
                height,
                format,
                has_valid_frame: true,
            })
        }
    }

    /// 重新创建 DDA 重复输出会话 (应对 HDR 切换或分辨率变动)
    pub fn recreate_duplication(&mut self, is_hdr: bool) -> Result<(), String> {
        info!("🔄 [DxgiCapturer] 重建 DDA 会话 (HDR={})...", is_hdr);
        unsafe {
            if self.device.GetDeviceRemovedReason().is_err() {
                return Err("D3D11 设备已复位，需全量重建".to_string());
            }

            let (_, new_output, new_monitor, new_dev_name, _) =
                find_adapter_and_output(Some(self.monitor))?;
            self.output = new_output;
            self.monitor = new_monitor;
            self.device_name = new_dev_name;
            self.duplication = create_duplication(&self.device, &self.output, is_hdr)?;
            self.is_hdr_display = is_hdr;
            self.sdr_white_scale = if is_hdr {
                query_monitor_sdr_white_scale(&self.device_name)
            } else {
                1.0
            };
            self.has_valid_frame = false;

            let mut frame_info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut probe_res = None;
            for _ in 0..3 {
                if self
                    .duplication
                    .AcquireNextFrame(20, &mut frame_info, &mut probe_res)
                    .is_ok()
                    && probe_res.is_some()
                {
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }

            if let Some(res) = probe_res {
                if let Ok(tex) = res.cast::<ID3D11Texture2D>() {
                    let mut desc = D3D11_TEXTURE2D_DESC::default();
                    tex.GetDesc(&mut desc);
                    self.ensure_staging_texture(&desc)?;
                    self.context.CopyResource(&self.staging_texture, &tex);
                    self.has_valid_frame = true;
                }
                let _ = self.duplication.ReleaseFrame();
            }

            Ok(())
        }
    }

    /// 动态核验并在必要时重建 Staging Texture
    fn ensure_staging_texture(&mut self, tex_desc: &D3D11_TEXTURE2D_DESC) -> Result<(), String> {
        if self.staging_desc.Width != tex_desc.Width
            || self.staging_desc.Height != tex_desc.Height
            || self.staging_desc.Format != tex_desc.Format
        {
            let new_staging_desc = D3D11_TEXTURE2D_DESC {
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

            let mut new_staging = None;
            unsafe {
                self.device
                    .CreateTexture2D(&new_staging_desc, None, Some(&mut new_staging))
                    .map_err(|e| format!("创建自适应 Staging Texture 失败: {:?}", e))?;
            }
            self.staging_texture =
                new_staging.ok_or_else(|| "Staging Texture 指针为空".to_string())?;
            self.staging_desc = new_staging_desc;
            self.width = tex_desc.Width as usize;
            self.height = tex_desc.Height as usize;
        }
        self.format = if self.is_hdr_display && tex_desc.Format == DXGI_FORMAT_R16G16B16A16_FLOAT
        {
            ScreenColorFormat::HdrScRgbFp16
        } else {
            ScreenColorFormat::SdrBgra8
        };
        Ok(())
    }

    /// 执行一次显存直取截图（自动跟随前台窗口所在显示器）
    pub fn capture_frame(&mut self) -> Result<RawCapturedFrame, String> {
        attach_default_desktop();

        unsafe {
            let t_start = Instant::now();

            // 若用户切换了所在显示器上的全屏游戏，无缝切换捕获目标显示器
            let fg_hwnd = GetForegroundWindow();
            if !fg_hwnd.is_invalid() {
                let fg_monitor = MonitorFromWindow(fg_hwnd, MONITOR_DEFAULTTONEAREST);
                if !fg_monitor.is_invalid() && fg_monitor != self.monitor {
                    info!("🖥️ [DxgiCapturer] 检测到前台窗口切换至其他显示器，切换捕获器目标...");
                    *self = Self::for_monitor(Some(fg_monitor))?;
                }
            }

            let (real_is_hdr, real_w, real_h) = probe_output_state(&self.output);
            if real_is_hdr != self.is_hdr_display
                || (real_w > 0 && real_w != self.width)
                || (real_h > 0 && real_h != self.height)
            {
                self.recreate_duplication(real_is_hdr)?;
            } else if self.is_hdr_display {
                self.sdr_white_scale = query_monitor_sdr_white_scale(&self.device_name);
            }

            // 抓取桌面帧：若已有有效缓存帧且屏幕静止，单次 16ms 等待后直接复用缓存，零 120ms 卡顿
            let mut frame_info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut desktop_resource = None;
            let max_attempts = if self.has_valid_frame { 1 } else { 4 };

            for _ in 0..max_attempts {
                let res =
                    self.duplication
                        .AcquireNextFrame(16, &mut frame_info, &mut desktop_resource);
                if res.is_ok() && desktop_resource.is_some() {
                    break;
                }
                if let Err(err) = res {
                    let code = err.code();
                    if code == DXGI_ERROR_ACCESS_LOST || code == DXGI_ERROR_INVALID_CALL {
                        warn!("⚠️ [DxgiCapturer] DDA 会话访问丢失 ({:?})", err);
                        self.has_valid_frame = false;
                        return Err(format!("DDA 会话访问丢失: {:?}", err));
                    } else if code == DXGI_ERROR_WAIT_TIMEOUT && self.has_valid_frame {
                        break;
                    }
                } else {
                    let _ = self.duplication.ReleaseFrame();
                }
                if !self.has_valid_frame {
                    std::thread::sleep(Duration::from_millis(5));
                }
            }

            if let Some(resource) = desktop_resource {
                if let Ok(desktop_texture) = resource.cast::<ID3D11Texture2D>() {
                    let mut desc = D3D11_TEXTURE2D_DESC::default();
                    desktop_texture.GetDesc(&mut desc);
                    self.ensure_staging_texture(&desc)?;
                    self.context.CopyResource(&self.staging_texture, &desktop_texture);
                    self.has_valid_frame = true;
                }
                let _ = self.duplication.ReleaseFrame();
            } else if !self.has_valid_frame {
                return Err("未能从 DDA 获取到有效画面帧".to_string());
            }

            debug!(
                "⚡ [DxgiCapturer] GPU 表面拷贝完成，耗时: {:.2} ms",
                t_start.elapsed().as_secs_f64() * 1000.0
            );

            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context
                .Map(&self.staging_texture, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                .map_err(|e| format!("Map Staging Texture 失败: {:?}", e))?;

            let row_pitch = mapped.RowPitch as usize;
            let total_bytes = row_pitch * self.height;
            let src_slice = std::slice::from_raw_parts(mapped.pData as *const u8, total_bytes);
            let has_content = src_slice.iter().step_by(1024).any(|&b| b != 0);
            let final_data = src_slice.to_vec();
            self.context.Unmap(&self.staging_texture, 0);

            if !has_content && !self.is_hdr_display {
                warn!("⚠️ [DxgiCapturer] 检测到全黑占位帧，启动 GDI 硬件兜底截屏...");
                if let Ok(gdi_frame) = capture_via_gdi() {
                    return Ok(gdi_frame);
                }
            }

            let is_fp16 = self.staging_desc.Format == DXGI_FORMAT_R16G16B16A16_FLOAT;
            self.format = if self.is_hdr_display && is_fp16 {
                ScreenColorFormat::HdrScRgbFp16
            } else {
                ScreenColorFormat::SdrBgra8
            };

            Ok(RawCapturedFrame {
                width: self.width,
                height: self.height,
                format: self.format,
                row_pitch,
                sdr_white_scale: self.sdr_white_scale,
                data: final_data,
            })
        }
    }
}

/// Win32 GDI 极速兜底截屏方案（支持多显示器前台矩形）
pub fn capture_via_gdi() -> Result<RawCapturedFrame, String> {
    attach_default_desktop();

    unsafe {
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: GetSystemMetrics(SM_CXSCREEN),
            bottom: GetSystemMetrics(SM_CYSCREEN),
        };

        let fg = GetForegroundWindow();
        if !fg.is_invalid() {
            let monitor = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
            if !monitor.is_invalid() {
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(monitor, &mut mi).as_bool() {
                    rect = mi.rcMonitor;
                }
            }
        }

        let width = (rect.right - rect.left).max(0) as usize;
        let height = (rect.bottom - rect.top).max(0) as usize;
        if width == 0 || height == 0 {
            return Err("GetMonitorInfoW / GetSystemMetrics 返回无效屏幕尺寸".to_string());
        }

        let h_screen_dc = GetDC(None);
        if h_screen_dc.is_invalid() {
            return Err("GetDC(None) 失败".to_string());
        }

        let h_mem_dc = CreateCompatibleDC(Some(h_screen_dc));
        if h_mem_dc.is_invalid() {
            let _ = ReleaseDC(None, h_screen_dc);
            return Err("CreateCompatibleDC 失败".to_string());
        }

        let h_bitmap = CreateCompatibleBitmap(h_screen_dc, width as i32, height as i32);
        if h_bitmap.is_invalid() {
            let _ = DeleteDC(h_mem_dc);
            let _ = ReleaseDC(None, h_screen_dc);
            return Err("CreateCompatibleBitmap 失败".to_string());
        }

        let old_obj = SelectObject(h_mem_dc, h_bitmap.into());
        let blt_res = BitBlt(
            h_mem_dc,
            0,
            0,
            width as i32,
            height as i32,
            Some(h_screen_dc),
            rect.left,
            rect.top,
            SRCCOPY,
        );

        let row_pitch = width * 4;
        let mut buffer = vec![0u8; row_pitch * height];

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: -(height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let bits_res = GetDIBits(
            h_mem_dc,
            h_bitmap,
            0,
            height as u32,
            Some(buffer.as_mut_ptr() as *mut _),
            &mut bmi,
            DIB_RGB_COLORS,
        );

        let _ = SelectObject(h_mem_dc, old_obj);
        let _ = DeleteObject(h_bitmap.into());
        let _ = DeleteDC(h_mem_dc);
        let _ = ReleaseDC(None, h_screen_dc);

        if blt_res.is_err() || bits_res == 0 {
            return Err("GDI BitBlt 或 GetDIBits 拷贝画面失败".to_string());
        }

        Ok(RawCapturedFrame {
            width,
            height,
            format: ScreenColorFormat::SdrBgra8,
            row_pitch,
            sdr_white_scale: 1.0,
            data: buffer,
        })
    }
}

/// 查询主桌面显示器的实时物理硬件显示信息
pub fn probe_display_info() -> Result<DisplayInfo, String> {
    unsafe {
        let (_, out, _, dev_name, _) = find_adapter_and_output(None)?;
        let out6 = out
            .cast::<IDXGIOutput6>()
            .map_err(|e| format!("Cast IDXGIOutput6 失败: {:?}", e))?;
        let desc1 = out6
            .GetDesc1()
            .map_err(|e| format!("IDXGIOutput6::GetDesc1 失败: {:?}", e))?;

        let is_hdr = is_hdr_color_space(desc1.ColorSpace, desc1.BitsPerColor);
        let w = (desc1.DesktopCoordinates.right - desc1.DesktopCoordinates.left).abs() as u32;
        let h = (desc1.DesktopCoordinates.bottom - desc1.DesktopCoordinates.top).abs() as u32;
        let sdr_white_scale = if is_hdr {
            query_monitor_sdr_white_scale(&dev_name)
        } else {
            1.0
        };
        let cs_name = if is_hdr {
            if desc1.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709 {
                "HDR (scRGB Linear)".to_string()
            } else {
                "HDR10 (Rec.2020 / PQ)".to_string()
            }
        } else {
            "SDR (IEC 61966-2-1 sRGB)".to_string()
        };

        Ok(DisplayInfo {
            is_hdr,
            color_space: desc1.ColorSpace.0 as u32,
            color_space_name: cs_name,
            bits_per_color: desc1.BitsPerColor,
            width: w,
            height: h,
            monitor_name: dev_name,
            sdr_white_nits: (sdr_white_scale * 80.0).round() as u32,
        })
    }
}
