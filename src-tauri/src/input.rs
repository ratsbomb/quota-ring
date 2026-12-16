// Explorer hosts this window in a different process. Give pointer input a native
// button owned by our UI thread while the webview paints the ring beneath it.
use std::{mem::size_of, ptr::null_mut};
use tauri::{Manager, WebviewWindow};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::*,
            Shell::{DefSubclassProc, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
};

struct Input {
    widget: WebviewWindow,
    button: HWND,
}

// WebView2 can move keyboard focus between the host and its children while the
// popup is opening. Only deactivation of the top-level window is a dismissal.
unsafe extern "system" fn details_messages(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if msg == WM_ACTIVATE && wp as u16 == WA_INACTIVE as u16 && IsWindowVisible(hwnd) != 0 {
        // Use the Tauri close handler to keep its visibility state in sync.
        PostMessageW(hwnd, WM_CLOSE, 0, 0);
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}

pub fn attach_details(details: &WebviewWindow) -> std::io::Result<()> {
    let hwnd = details.hwnd().map_err(std::io::Error::other)?.0;
    if unsafe { SetWindowSubclass(hwnd, Some(details_messages), 1, 0) } == 0 {
        return Err(std::io::Error::other(
            "Cannot attach details activation handler",
        ));
    }
    Ok(())
}

unsafe fn resize(parent: HWND, button: HWND) {
    let mut r = RECT::default();
    GetClientRect(parent, &mut r);
    SetWindowPos(button, HWND_TOP, 0, 0, r.right, r.bottom, SWP_NOACTIVATE);
}

// Explorer can change activation or capture between mouse-down and mouse-up.
// Dispatch one activation on press; keep standard button notifications for UIA and keyboard.
unsafe extern "system" fn button_messages(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            SendMessageW(
                GetParent(hwnd),
                WM_COMMAND,
                BN_CLICKED as WPARAM,
                hwnd as LPARAM,
            );
            0
        }
        WM_LBUTTONUP => 0,
        _ => DefSubclassProc(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn messages(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    data: usize,
) -> LRESULT {
    let input = &*(data as *const Input);
    match msg {
        // Keep the first press when the taskbar is inactive. The shell can
        // otherwise consume it while activating the reparented child window.
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_SIZE => {
            let button = input.button;
            let result = DefSubclassProc(hwnd, msg, wp, lp);
            resize(hwnd, button);
            result
        }
        WM_COMMAND if lp as HWND == input.button && wp >> 16 == BN_CLICKED as usize => {
            let widget = input.widget.clone();
            tauri::async_runtime::spawn(async move {
                let _ = super::toggle_details(widget.app_handle().clone(), widget);
            });
            0
        }
        WM_NCDESTROY => {
            drop(Box::from_raw(data as *mut Input));
            DefSubclassProc(hwnd, msg, wp, lp)
        }
        _ => DefSubclassProc(hwnd, msg, wp, lp),
    }
}

pub fn attach(widget: &WebviewWindow) -> std::io::Result<()> {
    let parent = widget.hwnd().map_err(std::io::Error::other)?.0;
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let korean = crate::locale::display_language() == "ko";
        let (name, tip) = match (widget.label().starts_with("widget-claude-"), korean) {
            (true, true) => (
                w!("Claude 5시간 잔여량 · 상세 보기"),
                w!("Claude 5시간 한도 중 남은 비율 · 클릭하여 상세 보기"),
            ),
            (true, false) => (
                w!("Claude five-hour quota · Show details"),
                w!("Remaining five-hour Claude quota · Click for details"),
            ),
            (false, true) => (
                w!("Codex 주간 잔여량 · 상세 보기"),
                w!("Codex 주간 한도 중 남은 비율 · 클릭하여 상세 보기"),
            ),
            (false, false) => (
                w!("Codex weekly quota · Show details"),
                w!("Remaining weekly Codex quota · Click for details"),
            ),
        };
        let button = CreateWindowExW(
            WS_EX_LAYERED,
            w!("BUTTON"),
            name,
            WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
            0,
            0,
            1,
            1,
            parent,
            null_mut(),
            instance,
            std::ptr::null(),
        );
        if button.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        // Alpha 1 keeps the child hit-testable. Alpha 0 would pass clicks through.
        if SetLayeredWindowAttributes(button, 0, 1, LWA_ALPHA) == 0 {
            return Err(std::io::Error::last_os_error());
        }
        let data = Box::into_raw(Box::new(Input {
            widget: widget.clone(),
            button,
        }));
        if SetWindowSubclass(parent, Some(messages), 1, data as usize) == 0 {
            drop(Box::from_raw(data));
            return Err(std::io::Error::other("Cannot attach taskbar input"));
        }
        if SetWindowSubclass(button, Some(button_messages), 1, 0) == 0 {
            return Err(std::io::Error::other("Cannot attach taskbar button input"));
        }
        resize(parent, button);
        let tooltip = CreateWindowExW(
            WS_EX_TOPMOST,
            TOOLTIPS_CLASSW,
            std::ptr::null(),
            WS_POPUP | TTS_ALWAYSTIP,
            0,
            0,
            0,
            0,
            parent,
            null_mut(),
            instance,
            std::ptr::null(),
        );
        if !tooltip.is_null() {
            let tool = TTTOOLINFOW {
                cbSize: size_of::<TTTOOLINFOW>() as u32,
                uFlags: TTF_SUBCLASS | TTF_IDISHWND,
                hwnd: parent,
                uId: button as usize,
                lpszText: tip.cast_mut(),
                ..Default::default()
            };
            SendMessageW(tooltip, TTM_ADDTOOLW, 0, &tool as *const _ as LPARAM);
        }
    }
    Ok(())
}
