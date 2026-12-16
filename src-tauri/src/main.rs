#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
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
#[tauri::command]
fn snapshot(state: tauri::State<Mutex<Snapshot>>) -> Snapshot {
    state.lock().unwrap().clone()
}

#[tauri::command]
fn toggle_details(app: tauri::AppHandle, widget: tauri::WebviewWindow) -> tauri::Result<()> {
    let details = app.get_webview_window("details").unwrap();
    if details.is_visible()? {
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
        .manage(Mutex::new(Snapshot::default()))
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
            TaskbarWindowController::new(app.handle(), "widget", |app, label| {
                let widget =
                    taskbar_window_builder(app, label, tauri::WebviewUrl::App("index.html".into()))
                        .title("Codex weekly usage")
                        .transparent(true)
                        .build()?;
                input::attach(&widget).map_err(tauri::Error::Io)?;
                Ok(widget)
            })
            .options(TaskbarContentHostOptions {
                preferred_width: Some(48.0),
                ..Default::default()
            })
            .start()?;
            let app = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let mut interval = tokio::time::interval(Duration::from_secs(60));
                interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                loop {
                    interval.tick().await;
                    let result = Codex.read().await;
                    let state = app.state::<Mutex<Snapshot>>();
                    let mut s = state.lock().unwrap();
                    match result {
                        Ok(value) => {
                            s.usage = Some(value);
                            s.updated = SystemTime::now()
                                .duration_since(UNIX_EPOCH)
                                .ok()
                                .map(|d| d.as_secs());
                            s.error = None;
                        }
                        Err(error) => {
                            s.error = Some(error);
                        }
                    }
                    let _ = app.emit("usage-updated", s.clone());
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("AI Usage Monitor startup failed");
}
