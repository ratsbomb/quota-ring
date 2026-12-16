#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod claude;
mod input;
mod locale;
mod provider;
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
    usage: Option<Usage>,
    updated: Option<u64>,
    error: Option<String>,
}
#[derive(Default, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Service {
    #[default]
    Codex,
    Claude,
}

#[derive(Default, Clone, Serialize)]
struct Dashboard {
    codex: Snapshot,
    claude: Snapshot,
    selected: Service,
}

#[tauri::command]
fn snapshot(state: tauri::State<Mutex<Dashboard>>) -> Dashboard {
    state.lock().unwrap().clone()
}

async fn monitor(app: tauri::AppHandle, service: Service, provider: impl Provider) {
    let mut interval = tokio::time::interval(Duration::from_secs(60));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        interval.tick().await;
        let result = provider.read().await;
        let state = app.state::<Mutex<Dashboard>>();
        let mut dashboard = state.lock().unwrap();
        let s = match service {
            Service::Codex => &mut dashboard.codex,
            Service::Claude => &mut dashboard.claude,
        };
        match result {
            Ok(usage) => {
                s.usage = Some(usage);
                s.updated = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .ok()
                    .map(|d| d.as_secs());
                s.error = None;
            }
            Err(error) => s.error = Some(error),
        }
        let _ = app.emit("usage-updated", dashboard.clone());
    }
}

#[tauri::command]
fn toggle_details(app: tauri::AppHandle, widget: tauri::WebviewWindow) -> tauri::Result<()> {
    let details = app.get_webview_window("details").unwrap();
    let selected = if widget.label().starts_with("widget-claude-") {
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

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|_, _, _| {}))
        .plugin(tauri_plugin_deskband11lib::init())
        .manage(Mutex::new(Dashboard::default()))
        .invoke_handler(tauri::generate_handler![
            locale::display_language,
            snapshot,
            toggle_details,
            dismiss_details,
            quit
        ])
        .on_window_event(|w, e| {
            if w.label() == "details" {
                if matches!(e, tauri::WindowEvent::Focused(false)) {
                    let _ = w.hide();
                }
                if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                    api.prevent_close();
                    let _ = w.hide();
                }
            }
        })
        .setup(|app| {
            for (base, title) in [
                ("widget", "Codex weekly usage"),
                ("widget-claude", "Claude five-hour usage"),
            ] {
                TaskbarWindowController::new(app.handle(), base, move |app, label| {
                    let widget = taskbar_window_builder(
                        app,
                        label,
                        tauri::WebviewUrl::App("index.html".into()),
                    )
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
                .start()?;
            }
            tauri::async_runtime::spawn(monitor(app.handle().clone(), Service::Codex, Codex));
            tauri::async_runtime::spawn(monitor(
                app.handle().clone(),
                Service::Claude,
                claude::Claude,
            ));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("AI Usage Monitor startup failed");
}
