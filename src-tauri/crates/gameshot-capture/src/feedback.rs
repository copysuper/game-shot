//! 零焦点微光 OSD 闪烁与快门音效反馈

use std::time::{Duration, Instant};
use tracing::debug;
use std::sync::LazyLock;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, DeleteObject, HGDIOBJ};
use windows::Win32::Media::Audio::{
    PlaySoundW, SND_ASYNC, SND_FILENAME, SND_MEMORY, SND_NODEFAULT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetSystemMetrics,
    PeekMessageW, RegisterClassW, SetLayeredWindowAttributes, SetWindowPos, ShowWindow,
    HWND_TOPMOST, LWA_ALPHA, PM_REMOVE, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SW_HIDE, SW_SHOWNOACTIVATE, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_EX_TOOLWINDOW,
    WS_POPUP,
};

/// 全局缓存的合成机械快门 WAV 音频字节流 (双帘幕拟真喀嗒声，3.5KB，零外部依赖)
static SHUTTER_WAV: LazyLock<Vec<u8>> = LazyLock::new(generate_camera_shutter_wav);

/// 生成 16-bit 22050Hz 单声道经典机械相机快门声 (前帘开启+后帘闭合)
fn generate_camera_shutter_wav() -> Vec<u8> {
    let sample_rate = 22050u32;
    let total_samples = (sample_rate as f32 * 0.09) as usize; // 90ms
    let mut pcm: Vec<i16> = Vec::with_capacity(total_samples);

    for i in 0..total_samples {
        let t = i as f32 / sample_rate as f32;
        let mut sample = 0.0f32;

        // 第 1 声：前帘开启轻脆爆裂 (0 ~ 25ms)
        if t < 0.025 {
            let env = (-t * 180.0).exp();
            let tone = (2.0 * std::f32::consts::PI * 1800.0 * t).sin()
                + 0.5 * (2.0 * std::f32::consts::PI * 3200.0 * t).sin();
            sample += tone * env * 24000.0;
        }

        // 第 2 声：后帘闭合沉稳回击 (35 ~ 80ms)
        if (0.035..0.080).contains(&t) {
            let dt = t - 0.035;
            let env = (-dt * 140.0).exp();
            let tone = (2.0 * std::f32::consts::PI * 1200.0 * dt).sin()
                + 0.6 * (2.0 * std::f32::consts::PI * 2400.0 * dt).sin();
            sample += tone * env * 28000.0;
        }

        let clamped = sample.clamp(-32767.0, 32767.0) as i16;
        pcm.push(clamped);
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

/// 异步播放系统机械快门音效 (内存极速解码播放，毫秒级响应)
pub fn play_shutter_sound(_volume_percent: u8) {
    unsafe {
        let wav = &*SHUTTER_WAV;
        let res = PlaySoundW(
            PCWSTR(wav.as_ptr() as *const u16),
            None,
            SND_ASYNC | SND_MEMORY,
        );
        if !res.as_bool() {
            // 若内存音频异常，无缝降级至 Windows 原生点击音
            let _ = PlaySoundW(
                w!("C:\\Windows\\Media\\Windows Navigation Start.wav"),
                None,
                SND_ASYNC | SND_FILENAME | SND_NODEFAULT,
            );
        }
    }
}

/// 弹出零激活、穿透式全屏白色微光快门闪烁动画 (不抢占前台游戏焦点)
pub fn show_shutter_overlay(duration_ms: u64) {
    std::thread::spawn(move || unsafe {
        let class_name = w!("GameShotOverlayClass");
        let brush = CreateSolidBrush(COLORREF(0x00FFFFFF)); // 纯白画刷

        let wnd_class = WNDCLASSW {
            lpfnWndProc: Some(overlay_wnd_proc),
            lpszClassName: class_name,
            hbrBackground: brush,
            ..Default::default()
        };
        let _ = RegisterClassW(&wnd_class);

        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let screen_h = GetSystemMetrics(SM_CYSCREEN);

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
            0,
            0,
            screen_w,
            screen_h,
            None,
            None,
            None,
            None,
        );

        if let Ok(h) = hwnd {
            if !h.is_invalid() {
                let initial_alpha = 150u8; // 微光初始透明度
                let _ = SetLayeredWindowAttributes(h, COLORREF(0), initial_alpha, LWA_ALPHA);
                let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                let _ = ShowWindow(h, SW_SHOWNOACTIVATE);

                let start_time = Instant::now();
                let dur = Duration::from_millis(duration_ms.max(20));

                loop {
                    let elapsed = start_time.elapsed();
                    if elapsed >= dur {
                        break;
                    }

                    // 线性计算透明度衰减
                    let progress = elapsed.as_secs_f32() / dur.as_secs_f32();
                    let alpha = ((1.0 - progress) * (initial_alpha as f32)) as u8;
                    let _ = SetLayeredWindowAttributes(h, COLORREF(0), alpha, LWA_ALPHA);

                    // 处理消息循环以保证刷新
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
        let _ = DeleteObject(HGDIOBJ(brush.0));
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
