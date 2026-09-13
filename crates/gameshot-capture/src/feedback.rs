//! 零焦点微光 OSD 闪烁与快门音效反馈

use std::time::{Duration, Instant};
use tracing::debug;
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, DeleteObject, HGDIOBJ};
use windows::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC, SND_NODEFAULT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetSystemMetrics,
    PeekMessageW, RegisterClassW, SetLayeredWindowAttributes, SetWindowPos, ShowWindow,
    HWND_TOPMOST, LWA_ALPHA, PM_REMOVE, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SW_HIDE, SW_SHOWNOACTIVATE, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_EX_TOOLWINDOW,
    WS_POPUP,
};

/// 异步播放系统快门声
pub fn play_shutter_sound(_volume_percent: u8) {
    unsafe {
        // 使用 Windows 内置 SnapShot / Camera 快门音效别名
        let res = PlaySoundW(w!("SnapShot"), None, SND_ASYNC | SND_NODEFAULT | SND_ALIAS);
        if !res.as_bool() {
            // 回退到通用提示音
            let _ = PlaySoundW(w!("SystemNotification"), None, SND_ASYNC | SND_NODEFAULT | SND_ALIAS);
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
