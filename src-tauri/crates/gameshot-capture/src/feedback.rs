//! 零焦点微光 OSD 闪烁与快门音效反馈

use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};
use tracing::debug;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, GetStockObject, MonitorFromWindow, HBRUSH, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, WHITE_BRUSH,
};
use windows::Win32::Media::Audio::{
    PlaySoundW, SND_ASYNC, SND_FILENAME, SND_MEMORY, SND_NODEFAULT, SND_PURGE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetForegroundWindow,
    GetSystemMetrics, PeekMessageW, RegisterClassW, SetLayeredWindowAttributes, SetWindowPos,
    ShowWindow, HWND_TOPMOST, LWA_ALPHA, PM_REMOVE, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SW_HIDE, SW_SHOWNOACTIVATE, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

/// 保存当前正在异步播放的 WAV 缓冲区，确保 `PlaySoundW(SND_ASYNC | SND_MEMORY)` 播放期间指针始终有效
static ACTIVE_SHUTTER_WAV: Mutex<Vec<u8>> = Mutex::new(Vec::new());
static OVERLAY_CLASS_INIT: Once = Once::new();

/// 生成按音量缩放的 16-bit 22050Hz 单声道机械快门 WAV（两段式清脆帘幕咔嗒声）
fn generate_camera_shutter_wav(volume_percent: u8) -> Vec<u8> {
    let gain = (volume_percent.min(100) as f32) / 100.0;
    let sample_rate = 22050u32;
    let total_samples = (sample_rate as f32 * 0.085) as usize;
    let mut pcm: Vec<i16> = Vec::with_capacity(total_samples);
    let mut rng_state = 0x9E37_79B9u32;

    for i in 0..total_samples {
        let t = i as f32 / sample_rate as f32;
        // 轻量 LCG 噪声模拟机械叶片摩擦瞬态
        rng_state = rng_state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = ((rng_state >> 16) as f32 / 32768.0) - 1.0;

        let mut sample = 0.0f32;
        if t < 0.022 {
            let env = (-t * 210.0).exp();
            let tone = (2.0 * std::f32::consts::PI * 1950.0 * t).sin()
                + 0.45 * (2.0 * std::f32::consts::PI * 3400.0 * t).sin()
                + 0.35 * noise;
            sample += tone * env * 22000.0;
        }
        if (0.030..0.075).contains(&t) {
            let dt = t - 0.030;
            let env = (-dt * 165.0).exp();
            let tone = (2.0 * std::f32::consts::PI * 1300.0 * dt).sin()
                + 0.5 * (2.0 * std::f32::consts::PI * 2600.0 * dt).sin()
                + 0.30 * noise;
            sample += tone * env * 26000.0;
        }

        let scaled = (sample * gain).clamp(-32767.0, 32767.0) as i16;
        pcm.push(scaled);
    }

    let data_len = (pcm.len() * 2) as u32;
    let riff_len = 36 + data_len;
    let mut wav = Vec::with_capacity(44 + data_len as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&riff_len.to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    for s in pcm {
        wav.extend_from_slice(&s.to_le_bytes());
    }
    wav
}

/// 异步播放按音量比例缩放的快门音效（0% 时静默跳过）
pub fn play_shutter_sound(volume_percent: u8) {
    if volume_percent == 0 {
        return;
    }

    let wav_bytes = generate_camera_shutter_wav(volume_percent);
    unsafe {
        // 先停止旧音轨再替换内存，防止正在异步读取的指针失效
        let _ = PlaySoundW(None, None, SND_PURGE);
        let mut guard = ACTIVE_SHUTTER_WAV
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *guard = wav_bytes;

        let res = PlaySoundW(
            PCWSTR(guard.as_ptr() as *const u16),
            None,
            SND_ASYNC | SND_MEMORY,
        );
        if !res.as_bool() {
            let _ = PlaySoundW(
                w!("C:\\Windows\\Media\\Windows Navigation Start.wav"),
                None,
                SND_ASYNC | SND_FILENAME | SND_NODEFAULT,
            );
        }
    }
}

/// 获取当前前台窗口所在显示器的桌面矩形（支持多显示器）
unsafe fn foreground_monitor_rect() -> RECT {
    let fg = GetForegroundWindow();
    if !fg.is_invalid() {
        let monitor = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        if !monitor.is_invalid() {
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(monitor, &mut mi).as_bool() {
                return mi.rcMonitor;
            }
        }
    }
    RECT {
        left: 0,
        top: 0,
        right: GetSystemMetrics(SM_CXSCREEN),
        bottom: GetSystemMetrics(SM_CYSCREEN),
    }
}

/// 弹出零激活、穿透式全屏白色微光快门闪烁动画（覆盖前台显示器且不抢占游戏焦点）
pub fn show_shutter_overlay(duration_ms: u64) {
    let rect = unsafe { foreground_monitor_rect() };
    let width = (rect.right - rect.left).max(1);
    let height = (rect.bottom - rect.top).max(1);

    std::thread::spawn(move || unsafe {
        let class_name = w!("GameShotOverlayClass");
        OVERLAY_CLASS_INIT.call_once(|| {
            // 使用系统库存白色画刷（无需 DeleteObject，避免二次弹窗引用悬空画刷）
            let white_brush = HBRUSH(GetStockObject(WHITE_BRUSH).0);
            let wnd_class = WNDCLASSW {
                lpfnWndProc: Some(overlay_wnd_proc),
                lpszClassName: class_name,
                hbrBackground: white_brush,
                ..Default::default()
            };
            let _ = RegisterClassW(&wnd_class);
        });

        let ex_style = WS_EX_TOPMOST
            | WS_EX_TRANSPARENT
            | WS_EX_NOACTIVATE
            | WS_EX_LAYERED
            | WS_EX_TOOLWINDOW;

        let hwnd = CreateWindowExW(
            ex_style,
            class_name,
            w!("GameShotShutterOverlay"),
            WS_POPUP,
            rect.left,
            rect.top,
            width,
            height,
            None,
            None,
            None,
            None,
        );

        if let Ok(h) = hwnd {
            if !h.is_invalid() {
                let initial_alpha = 140u8;
                let _ = SetLayeredWindowAttributes(h, COLORREF(0), initial_alpha, LWA_ALPHA);
                let _ = SetWindowPos(
                    h,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
                let _ = ShowWindow(h, SW_SHOWNOACTIVATE);

                let start_time = Instant::now();
                let dur = Duration::from_millis(duration_ms.max(20));

                loop {
                    let elapsed = start_time.elapsed();
                    if elapsed >= dur {
                        break;
                    }

                    let progress = elapsed.as_secs_f32() / dur.as_secs_f32();
                    let alpha = ((1.0 - progress) * (initial_alpha as f32)) as u8;
                    let _ = SetLayeredWindowAttributes(h, COLORREF(0), alpha, LWA_ALPHA);

                    let mut msg = Default::default();
                    while PeekMessageW(&mut msg, Some(h), 0, 0, PM_REMOVE).as_bool() {
                        let _ = DispatchMessageW(&msg);
                    }
                    std::thread::sleep(Duration::from_millis(8));
                }

                let _ = ShowWindow(h, SW_HIDE);
                let _ = DestroyWindow(h);
            }
        }
        debug!("✨ [Feedback] 快门微光 OSD 淡出完成 (耗时: {} ms)", duration_ms);
    });
}

unsafe extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}
