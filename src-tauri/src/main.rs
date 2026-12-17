#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod claude;
mod cli;
mod input;
mod locale;
mod provider;
mod startup;
use cli::Source;
use provider::{Codex, Provider, Usage};
use serde::Serialize;
use std::{
    sync::Mutex,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{Emitter, Manager, PhysicalPosition};
use tauri_plugin_deskband11lib::{
    taskbar_window_builder, TaskbarContentHostOptions, TaskbarWindowController,
};

#[derive(Default, Clone, Serialize)]
struct Snapshot {
    source: Source,
    usage: Option<Usage>,
    updated: Option<u64>,
    error: Option<String>,
    signed_in: Option<bool>,
}
#[derive(Default, Clone, Copy, PartialEq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Service {
    #[default]
    Codex,
    Claude,
    Status,
}

#[derive(Default, Clone, Serialize)]
struct Dashboard {
    codex: Snapshot,
    claude: Snapshot,
    selected: Service,
}

impl Dashboard {
    fn visible_rings(&self) -> [bool; 3] {
        let codex = self.codex.signed_in == Some(true);
        let claude = self.claude.signed_in == Some(true);
        let status = !codex && !claude && self.codex.error.is_some() && self.claude.error.is_some();
        [codex, claude, status]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_ring_only_replaces_an_empty_set_of_checked_services() {
        let mut d = Dashboard::default();
        assert_eq!(d.visible_rings(), [false, false, false]);
        d.codex.error = Some("unavailable".into());
        assert_eq!(d.visible_rings(), [false, false, false]);
        d.claude.error = Some("signed out".into());
        d.claude.signed_in = Some(false);
        assert_eq!(d.visible_rings(), [false, false, true]);
        d.codex.signed_in = Some(true);
        assert_eq!(d.visible_rings(), [true, false, false]);
        d.claude.signed_in = Some(true);
        assert_eq!(d.visible_rings(), [true, true, false]);
        d.codex.signed_in = Some(false);
        assert_eq!(d.visible_rings(), [false, true, false]);
        d.claude.signed_in = Some(false);
        assert_eq!(d.visible_rings(), [false, false, true]);
    }
}

#[tauri::command]
fn snapshot(state: tauri::State<Mutex<Dashboard>>) -> Dashboard {
    state.lock().unwrap().clone()
}

thread_local! {
    static RINGS: std::cell::RefCell<[Option<tauri_plugin_deskband11lib::TaskbarWindowHandle<tauri::Wry>>; 3]> = const { std::cell::RefCell::new([None,None,None]) };
}

fn update_ring(app: &tauri::AppHandle, service: Service, signed_in: bool) {
    RINGS.with_borrow_mut(|rings| {
        let slot = &mut rings[service as usize];
        if !signed_in {
            if let Some(controller) = slot.take() {
                controller.stop();
            }
            return;
        }
        if slot.is_some() {
            return;
        }
        let (base, title) = match service {
            Service::Codex => ("widget", "Codex quota usage"),
            Service::Claude => ("widget-claude", "Claude five-hour usage"),
            Service::Status => ("widget-status", "Quota Ring connection status"),
        };
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let generation = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        *slot =
            TaskbarWindowController::new(app, format!("{base}-{generation}"), move |app, label| {
                let widget =
                    taskbar_window_builder(app, label, tauri::WebviewUrl::App("index.html".into()))
                        .title(title)
                        .transparent(true)
                        .build()?;
                input::attach(&widget).map_err(tauri::Error::Io)?;
                Ok(widget)
            })
            .options(TaskbarContentHostOptions {
                preferred_width: Some(48.0),
                // Move the visible ring and its native click target directly to the new slot.
                animate_layout_changes: Some(false),
                ..Default::default()
            })
            .start()
            .ok();
    });
}

#[derive(Default)]
struct Refresh {
    codex: tokio::sync::Notify,
    claude: tokio::sync::Notify,
}

#[tauri::command]
fn set_source(app: tauri::AppHandle, service: Service, source: Source) -> Result<(), String> {
    let state = app.state::<Mutex<Dashboard>>();
    let refresh = app.state::<Refresh>();
    let mut dashboard = state.lock().unwrap();
    let (slot, key, notify) = match service {
        Service::Codex => (&mut dashboard.codex, "CodexSource", &refresh.codex),
        Service::Claude => (&mut dashboard.claude, "ClaudeSource", &refresh.claude),
        Service::Status => return Err("Invalid service".into()),
    };
    if slot.source != source {
        source.save(key).map_err(|e| e.to_string())?;
        // Clear all values from the previous account before starting a new read.
        *slot = Snapshot {
            source,
            ..Default::default()
        };
        let _ = app.emit("usage-updated", dashboard.clone());
        notify.notify_one();
    }
    Ok(())
}

async fn monitor(app: tauri::AppHandle, service: Service, provider: impl Provider) {
    let refresh = app.state::<Refresh>();
    let notify = match service {
        Service::Codex => &refresh.codex,
        Service::Claude => &refresh.claude,
        Service::Status => unreachable!(),
    };
    let mut interval = tokio::time::interval(Duration::from_secs(60));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            _ = interval.tick() => {},
            _ = notify.notified() => interval.reset(),
        }
        let state = app.state::<Mutex<Dashboard>>();
        let source = {
            let dashboard = state.lock().unwrap();
            match service {
                Service::Codex => dashboard.codex.source,
                Service::Claude => dashboard.claude.source,
                Service::Status => unreachable!(),
            }
        };
        let (result, signed_in) = tokio::select! {
            _ = notify.notified() => {
                interval.reset_immediately();
                continue;
            }
            response = async {
                let result = provider.read(source).await;
                let signed_in = if result.is_ok() { Some(true) } else { provider.signed_in(source).await };
                (result, signed_in)
            } => response,
        };
        let mut dashboard = state.lock().unwrap();
        let s = match service {
            Service::Codex => &mut dashboard.codex,
            Service::Claude => &mut dashboard.claude,
            Service::Status => unreachable!(),
        };
        if s.source != source {
            continue;
        }
        match result {
            Ok(usage) => {
                s.usage = Some(usage);
                s.updated = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .ok()
                    .map(|d| d.as_secs());
                s.error = None;
            }
            Err(error) => {
                if signed_in == Some(false) {
                    *s = Snapshot {
                        source,
                        ..Default::default()
                    };
                }
                s.error = Some(error);
            }
        }
        if signed_in.is_some() {
            s.signed_in = signed_in;
        }
        let _ = app.emit("usage-updated", dashboard.clone());
        drop(dashboard);
        let ui = app.clone();
        let _ = app.run_on_main_thread(move || {
            let state = ui.state::<Mutex<Dashboard>>();
            let dashboard = state.lock().unwrap();
            let visible = dashboard.visible_rings();
            let close = !visible[dashboard.selected as usize];
            drop(dashboard);
            if close {
                if let Some(details) = ui.get_webview_window("details") {
                    let _ = details.hide();
                }
            }
            for ring in [Service::Codex, Service::Claude, Service::Status] {
                update_ring(&ui, ring, visible[ring as usize]);
            }
        });
    }
}

#[tauri::command]
fn toggle_details(app: tauri::AppHandle, widget: tauri::WebviewWindow) -> tauri::Result<()> {
    let details = app.get_webview_window("details").unwrap();
    let selected = if widget.label().starts_with("widget-status-") {
        Service::Status
    } else if widget.label().starts_with("widget-claude-") {
        Service::Claude
    } else {
        Service::Codex
    };
    let visible = details.is_visible()?;
    let close = {
        let state = app.state::<Mutex<Dashboard>>();
        let mut dashboard = state.lock().unwrap();
        let close = visible && selected == dashboard.selected;
        dashboard.selected = selected;
        app.emit("usage-updated", dashboard.clone())?;
        close
    };
    if close {
        return details.hide();
    }
    {
        let p = widget.outer_position()?;
        let size = details.outer_size()?;
        if let Some(monitor) = widget.current_monitor()? {
            let work = monitor.work_area();
            let x = p.x.clamp(
                work.position.x,
                (work.position.x + work.size.width as i32 - size.width as i32).max(work.position.x),
            );
            let y = (p.y - size.height as i32).clamp(
                work.position.y,
                (work.position.y + work.size.height as i32 - size.height as i32)
                    .max(work.position.y),
            );
            details.set_position(PhysicalPosition::new(x, y))?;
        }
    }
    details.show()?;
    details.set_focus()
}
#[tauri::command]
fn dismiss_details(window: tauri::WebviewWindow) -> tauri::Result<()> {
    if window.label() == "details" {
        window.hide()?;
    }
    Ok(())
}
#[tauri::command]
fn quit(app: tauri::AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn compare_release(app: tauri::AppHandle, tag: String) -> Result<bool, String> {
    let installed = &app.package_info().version;
    let latest = tag
        .strip_prefix('v')
        .unwrap_or(&tag)
        .parse()
        .map_err(|_| "Invalid release version")?;
    Ok(installed < &latest)
}

#[tauri::command]
fn open_release() -> Result<(), String> {
    std::process::Command::new("explorer.exe")
        .arg("https://github.com/ratsbomb/quota-ring/releases/latest")
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|_, _, _| {}))
        .plugin(tauri_plugin_deskband11lib::init())
        .manage(Refresh::default())
        .manage(Mutex::new(Dashboard {
            codex: Snapshot {
                source: Source::load("CodexSource"),
                ..Default::default()
            },
            claude: Snapshot {
                source: Source::load("ClaudeSource"),
                ..Default::default()
            },
            ..Default::default()
        }))
        .invoke_handler(tauri::generate_handler![
            locale::display_language,
            snapshot,
            set_source,
            toggle_details,
            dismiss_details,
            compare_release,
            startup::start_at_login,
            startup::set_start_at_login,
            open_release,
            quit
        ])
        .on_window_event(|w, e| {
            if w.label() == "details" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                    api.prevent_close();
                    let _ = w.hide();
                }
            }
        })
        .setup(|app| {
            input::attach_details(&app.get_webview_window("details").unwrap())?;
            tauri::async_runtime::spawn(monitor(app.handle().clone(), Service::Codex, Codex));
            tauri::async_runtime::spawn(monitor(
                app.handle().clone(),
                Service::Claude,
                claude::Claude,
            ));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Quota Ring startup failed");
}
