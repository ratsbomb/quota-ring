// Explorer hosts this window in a different process. Give pointer input a native
// button owned by our UI thread while the webview paints the ring beneath it.
use std::{cell::Cell, mem::size_of, ptr::null_mut};
use tauri::{Manager, WebviewWindow};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::{
            GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
        },
        System::{LibraryLoader::GetModuleHandleW, Registry::*},
        UI::{
            Controls::*,
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT},
            Shell::{DefSubclassProc, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
};

struct Input {
    widget: WebviewWindow,
    button: HWND,
    hovered: Cell<bool>,
    tooltip: Cell<HWND>,
}

impl Input {
    unsafe fn tool(&self) -> TTTOOLINFOW {
        TTTOOLINFOW {
            cbSize: size_of::<TTTOOLINFOW>() as u32,
            hwnd: GetParent(self.button),
            uId: self.button as usize,
            uFlags: TTF_TRACK | TTF_ABSOLUTE | TTF_IDISHWND,
            ..Default::default()
        }
    }

    unsafe fn show_tip(&self, visible: bool) {
        if !self.tooltip.get().is_null() {
            SendMessageW(
                self.tooltip.get(),
                TTM_TRACKACTIVATE,
                visible as usize,
                &self.tool() as *const _ as LPARAM,
            );
        }
    }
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
    data: usize,
) -> LRESULT {
    let input = &*(data as *const Input);
    match msg {
        WM_MOUSEMOVE if !input.hovered.get() => {
            let mut track = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                ..Default::default()
            };
            if TrackMouseEvent(&mut track) != 0 {
                input.hovered.set(true);
                input.show_tip(true);
                let _ = input
                    .widget
                    .eval("document.documentElement.classList.add('ring-hover')");
            }
            DefSubclassProc(hwnd, msg, wp, lp)
        }
        WM_MOUSELEAVE => {
            input.hovered.set(false);
            input.show_tip(false);
            let _ = input
                .widget
                .eval("document.documentElement.classList.remove('ring-hover')");
            DefSubclassProc(hwnd, msg, wp, lp)
        }
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            input.show_tip(false);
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

unsafe fn position_tooltip(input: &Input, tip: HWND, parent: HWND) -> LRESULT {
    let mut light = 1u32;
    let mut len = size_of::<u32>() as u32;
    RegGetValueW(
        HKEY_CURRENT_USER,
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
        w!("SystemUsesLightTheme"),
        RRF_RT_REG_DWORD,
        null_mut(),
        (&mut light as *mut u32).cast(),
        &mut len,
    );
    let (bg, fg) = if light == 0 {
        (0x303030, 0xffffff)
    } else {
        (0xfafafa, 0x202020)
    };
    SendMessageW(tip, TTM_SETTIPBKCOLOR, bg, 0);
    SendMessageW(tip, TTM_SETTIPTEXTCOLOR, fg, 0);
    let tool = TTTOOLINFOW {
        cbSize: size_of::<TTTOOLINFOW>() as u32,
        hwnd: parent,
        uId: input.button as usize,
        uFlags: TTF_IDISHWND,
        ..Default::default()
    };
    let size = SendMessageW(tip, TTM_GETBUBBLESIZE, 0, &tool as *const _ as LPARAM);
    let mut ring = RECT::default();
    let mut monitor = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if size <= 0
        || GetWindowRect(input.button, &mut ring) == 0
        || GetMonitorInfoW(
            MonitorFromWindow(parent, MONITOR_DEFAULTTONEAREST),
            &mut monitor,
        ) == 0
    {
        return 0;
    }
    let width = size as u16 as i32;
    let height = (size >> 16) as u16 as i32;
    let gap = (6 * GetDpiForWindow(parent) / 96) as i32;
    let work = monitor.rcWork;
    let x = ((ring.left + ring.right - width) / 2)
        .clamp(work.left, (work.right - width).max(work.left));
    let above = ring.top - height - gap;
    let y = if above >= work.top {
        above
    } else {
        ring.bottom + gap
    };
    SetWindowPos(
        tip,
        HWND_TOPMOST,
        x,
        y.clamp(work.top, (work.bottom - height).max(work.top)),
        width,
        height,
        SWP_NOACTIVATE,
    );
    1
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
        WM_NOTIFY if lp != 0 && (*(lp as *const NMHDR)).code == TTN_SHOW => {
            position_tooltip(input, (*(lp as *const NMHDR)).hwndFrom, hwnd)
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
        let (name, tip) = if widget.label().starts_with("widget-status-") {
            let status = if korean {
                w!("서비스 연결 상태")
            } else {
                w!("Service connection status")
            };
            (status, status)
        } else {
            match (widget.label().starts_with("widget-claude-"), korean) {
                (true, true) => (
                    w!("Claude 5시간 잔여량 · 상세 보기"),
                    w!("안녕하세요, Claude예요!"),
                ),
                (true, false) => (
                    w!("Claude five-hour quota · Show details"),
                    w!("Hi, I'm Claude!"),
                ),
                (false, true) => (
                    w!("Codex 주간 잔여량 · 상세 보기"),
                    w!("안녕하세요, Codex예요!"),
                ),
                (false, false) => (
                    w!("Codex weekly quota · Show details"),
                    w!("Hi, I'm Codex!"),
                ),
            }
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
            hovered: Cell::new(false),
            tooltip: Cell::new(null_mut()),
        }));
        if SetWindowSubclass(parent, Some(messages), 1, data as usize) == 0 {
            drop(Box::from_raw(data));
            return Err(std::io::Error::other("Cannot attach taskbar input"));
        }
        if SetWindowSubclass(button, Some(button_messages), 1, data as usize) == 0 {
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
            SetWindowTheme(tooltip, w!(""), w!(""));
            let tool = TTTOOLINFOW {
                lpszText: tip.cast_mut(),
                ..(*data).tool()
            };
            SendMessageW(tooltip, TTM_ADDTOOLW, 0, &tool as *const _ as LPARAM);
            (*data).tooltip.set(tooltip);
        }
    }
    Ok(())
}
