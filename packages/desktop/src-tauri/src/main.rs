#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use ohmyc_desktop_lib::popover::{position_under_tray, MonitorBounds, PopoverState, TrayRect};
use ohmyc_desktop_lib::tray::{classify_click, TrayClick, TrayMenuId};
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
#[cfg(not(debug_assertions))]
use tauri::WindowEvent;
use tauri::{Emitter, Manager, PhysicalSize};

struct PopoverGuard(Mutex<PopoverState>);

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(PopoverGuard(Mutex::new(PopoverState::Hidden)))
        .invoke_handler(tauri::generate_handler![
            hide_popover,
            set_popover_height,
            ohmyc_desktop_lib::windows::open_main_window,
            ohmyc_desktop_lib::api::timeline::timeline_heatmap,
            ohmyc_desktop_lib::api::timeline::timeline_events,
            ohmyc_desktop_lib::api::timeline::timeline_session,
            ohmyc_desktop_lib::api::timeline::timeline_projects,
            ohmyc_desktop_lib::api::timeline::timeline_years,
            ohmyc_desktop_lib::api::timeline::timeline_status,
            ohmyc_desktop_lib::api::timeline::timeline_summary,
            ohmyc_desktop_lib::api::timeline::timeline_skill_usage,
            ohmyc_desktop_lib::api::setup::setup_status,
            ohmyc_desktop_lib::api::agents::agents_list,
            ohmyc_desktop_lib::api::agents::agents_get,
            ohmyc_desktop_lib::api::skills::skills_list,
            ohmyc_desktop_lib::api::skills::skills_get,
            ohmyc_desktop_lib::api::commands::commands_list,
            ohmyc_desktop_lib::api::commands::commands_get,
            ohmyc_desktop_lib::api::settings::settings_get,
            ohmyc_desktop_lib::api::settings::settings_set,
            ohmyc_desktop_lib::api::settings::settings_open_input_monitoring,
            ohmyc_desktop_lib::api::configs::configs_mcp,
            ohmyc_desktop_lib::api::configs::configs_hooks,
            ohmyc_desktop_lib::api::configs::configs_lsp,
            ohmyc_desktop_lib::api::store::store_agents_list,
            ohmyc_desktop_lib::api::store::store_agents_get,
            ohmyc_desktop_lib::api::store::store_agents_create,
            ohmyc_desktop_lib::api::store::store_agents_update,
            ohmyc_desktop_lib::api::store::store_agents_delete,
            ohmyc_desktop_lib::api::store::store_skills_list,
            ohmyc_desktop_lib::api::store::store_skills_get,
            ohmyc_desktop_lib::api::store::store_skills_create,
            ohmyc_desktop_lib::api::store::store_skills_update,
            ohmyc_desktop_lib::api::store::store_skills_delete,
            ohmyc_desktop_lib::api::store::store_commands_list,
            ohmyc_desktop_lib::api::store::store_commands_get,
            ohmyc_desktop_lib::api::store::store_commands_create,
            ohmyc_desktop_lib::api::store::store_commands_update,
            ohmyc_desktop_lib::api::store::store_commands_delete,
            ohmyc_desktop_lib::api::store::store_model_configs_list,
            ohmyc_desktop_lib::api::store::store_model_configs_get,
            ohmyc_desktop_lib::api::store::store_model_configs_create,
            ohmyc_desktop_lib::api::store::store_model_configs_update,
            ohmyc_desktop_lib::api::store::store_model_configs_delete,
            ohmyc_desktop_lib::api::plugins::plugins_list,
            ohmyc_desktop_lib::api::plugins::plugins_get,
            ohmyc_desktop_lib::api::plugins::marketplaces_list,
            ohmyc_desktop_lib::api::plugins::marketplaces_get,
            ohmyc_desktop_lib::api::quota::quota_list,
            ohmyc_desktop_lib::api::quota::quota_refresh,
            ohmyc_desktop_lib::api::update::update_get_state,
            ohmyc_desktop_lib::timeline::manager::update_timeline,
            ohmyc_desktop_lib::api::update::update_check,
            ohmyc_desktop_lib::api::update::update_set_channel,
            ohmyc_desktop_lib::api::update::update_install_and_restart,
            ohmyc_desktop_lib::api::assistant::assistant_snapshot,
            ohmyc_desktop_lib::api::assistant::assistant_set_layout,
            ohmyc_desktop_lib::api::assistant::assistant_start_drag,
            ohmyc_desktop_lib::api::assistant::assistant_open_session,
            ohmyc_desktop_lib::api::assistant::assistant_mark_viewed,
        ])
        .setup(|app| {
            let update_manager = ohmyc_desktop_lib::updater::UpdateManager::from_app(app.handle())
                .map_err(|error| std::io::Error::other(error.message))?;
            app.manage(update_manager);
            ohmyc_desktop_lib::timeline::schedule(app.handle().clone());
            #[cfg(not(debug_assertions))]
            app.state::<ohmyc_desktop_lib::updater::UpdateManager>()
                .inner()
                .clone()
                .spawn_scheduler(app.handle().clone());
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            // Tray menu (right-click)
            let open_item = MenuItem::with_id(
                app,
                TrayMenuId::OpenMain.as_str(),
                "Open OhMyC",
                true,
                Some("CmdOrCtrl+O"),
            )?;
            let quit_item = MenuItem::with_id(app, TrayMenuId::Quit.as_str(), "Quit OhMyC", true, Some("CmdOrCtrl+Q"))?;
            let menu = Menu::with_items(app, &[&open_item, &quit_item])?;

            // Tray icon
            let _tray = TrayIconBuilder::with_id("main")
                .icon(tauri::include_image!("icons/mac-computer-tray-Template@2x.png"))
                .icon_as_template(true)
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match TrayMenuId::from_id(event.id.as_ref()) {
                    Some(TrayMenuId::Quit) => app.exit(0),
                    Some(TrayMenuId::OpenMain) => {
                        let _ = ohmyc_desktop_lib::windows::open_main_window(app.clone());
                    }
                    None => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button,
                        button_state,
                        rect,
                        ..
                    } = event
                    {
                        let button_str = match button {
                            MouseButton::Left => "Left",
                            MouseButton::Right => "Right",
                            _ => return,
                        };
                        let state_str = match button_state {
                            MouseButtonState::Up => "Up",
                            MouseButtonState::Down => "Down",
                        };
                        let Some(click) = classify_click(button_str, state_str) else {
                            return;
                        };
                        let app = tray.app_handle();
                        match click {
                            TrayClick::Left => {
                                let pos = rect.position.to_physical::<i32>(1.0);
                                let sz = rect.size.to_physical::<u32>(1.0);
                                ohmyc_desktop_lib::quota_poller::log_line(
                                    "ui-events.log",
                                    &format!(
                                        "{} tray click Left rect={},{} {}x{}",
                                        chrono::Local::now().to_rfc3339(),
                                        pos.x,
                                        pos.y,
                                        sz.width,
                                        sz.height
                                    ),
                                );
                                toggle_popover(
                                    app,
                                    TrayRect {
                                        x: pos.x,
                                        y: pos.y,
                                        width: sz.width,
                                        height: sz.height,
                                    },
                                );
                            }
                            TrayClick::Right => {
                                // Menu shows automatically via .menu(&menu).
                            }
                        }
                    }
                })
                .build(app)?;

            #[cfg(target_os = "macos")]
            ohmyc_desktop_lib::tray_stats::macos::start(_tray)?;

            // Apply the persisted tray visibility (env > settings file > default).
            ohmyc_desktop_lib::api::settings::apply_menubar_visibility(
                app.handle(),
                ohmyc_core::settings::resolve().menubar_icon_visible.value,
            );

            let popover_window = app.get_webview_window("popover").unwrap();

            // The web layer paints the popover chrome. Avoid macOS vibrancy here:
            // it adds a second rounded shell around the opaque card and can wash
            // out small labels against light desktop content.
            #[cfg(not(debug_assertions))]
            {
                let app_handle = app.handle().clone();
                popover_window.on_window_event(move |event| {
                    if let WindowEvent::Focused(false) = event {
                        if let Some(win) = app_handle.get_webview_window("popover") {
                            let _ = win.hide();
                            let guard = app_handle.state::<PopoverGuard>();
                            let mut state = guard.0.lock().unwrap();
                            *state = state.hide();
                        }
                    }
                });
            }

            // Dev builds show the popover on launch (the tray icon is often
            // occluded by the notch) and skip blur auto-hide so devtools stay usable.
            // Position under a synthetic top-right tray rect so layout matches production.
            #[cfg(debug_assertions)]
            {
                let size = popover_window.outer_size().unwrap_or(PhysicalSize::new(360, 440));
                let monitor = popover_window
                    .current_monitor()
                    .ok()
                    .flatten()
                    .map(|m| MonitorBounds {
                        x: m.position().x,
                        y: m.position().y,
                        width: m.size().width,
                        height: m.size().height,
                    })
                    .unwrap_or(MonitorBounds {
                        x: 0,
                        y: 0,
                        width: 1920,
                        height: 1080,
                    });
                let tray = TrayRect {
                    x: monitor.x + monitor.width as i32 - 48,
                    y: monitor.y,
                    width: 24,
                    height: 24,
                };
                let pos = position_under_tray(tray, size, monitor);
                let _ = popover_window.set_position(pos);
                let _ = popover_window.show();
                *app.state::<PopoverGuard>().0.lock().unwrap() = PopoverState::Visible;
            }

            // Filesystem watcher → frontend "fs:changed" events.
            ohmyc_desktop_lib::events::spawn_watcher(&app.handle().clone());

            // Quota poller: shared cache + `quota:changed` events every 5 min
            // (OHMYC_QUOTA_POLL_SECS overrides).
            app.manage(ohmyc_desktop_lib::quota_poller::QuotaCache::default());
            ohmyc_desktop_lib::quota_poller::spawn_poller(&app.handle().clone());

            // Assistant panel: nothing is built or bound unless it is enabled.
            app.manage(ohmyc_desktop_lib::assistant::AssistantRuntime::default());
            ohmyc_desktop_lib::assistant::apply_enabled(
                app.handle(),
                ohmyc_core::settings::resolve().assistant_enabled.value,
            );

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| {
            #[cfg(target_os = "macos")]
            {
                if let tauri::RunEvent::Reopen { .. } = event {
                    if let Err(e) = ohmyc_desktop_lib::windows::open_main_window(app_handle.clone()) {
                        ohmyc_desktop_lib::quota_poller::log_line(
                            "ui-events.log",
                            &format!("{} reopen main window failed: {e}", chrono::Local::now().to_rfc3339()),
                        );
                    }
                }
            }
            #[cfg(not(target_os = "macos"))]
            {
                let _ = (app_handle, &event);
            }
        });
}

#[tauri::command]
fn hide_popover(app: tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("popover") {
        // Hide outside the lock to mirror toggle_popover's reentrancy-safe pattern.
        let _ = win.hide();
        *app.state::<PopoverGuard>().0.lock().unwrap() = PopoverState::Hidden;
    }
}

/// Resize the popover window to fit its web content. The window is declared
/// compact (367×340) and grows/shrinks as sections (e.g. Quota) appear or
/// disappear; the web layer reports its rendered height on every change.
#[tauri::command]
fn set_popover_height(app: tauri::AppHandle, height: f64) {
    let Some(win) = app.get_webview_window("popover") else {
        return;
    };
    // 48px margin below the menu bar keeps the popover off the screen edge.
    // The reported height is CSS px, so compare against the monitor's logical
    // height (physical pixels would double the cap on Retina displays).
    let scale = win.scale_factor().unwrap_or(1.0);
    let max = win
        .current_monitor()
        .ok()
        .flatten()
        .map(|m| m.size().to_logical::<f64>(scale).height - 48.0)
        .unwrap_or(800.0);
    let clamped = ohmyc_desktop_lib::popover::clamp_popover_height(height, max);
    let current = win
        .inner_size()
        .unwrap_or(PhysicalSize::new(367, 340))
        .to_logical::<f64>(scale);
    let _ = win.set_size(tauri::Size::Logical(tauri::LogicalSize::new(current.width, clamped)));
}

/// Push the quota cache to a window — now, and twice more on a short delay.
/// A webview that was suspended while hidden may still be resuming when
/// `show()` returns, and a single immediate emit can land before its event
/// loop is ready (observed: popover showing the app-start snapshot until the
/// user clicked several more times).
fn push_quota_cache(app: &tauri::AppHandle, window: &tauri::WebviewWindow) {
    let push = |app: &tauri::AppHandle, window: &tauri::WebviewWindow| {
        let snapshots = app.state::<ohmyc_desktop_lib::quota_poller::QuotaCache>().get();
        if !snapshots.is_empty() {
            let _ = window.emit(ohmyc_desktop_lib::quota_poller::QUOTA_CHANGED_EVENT, snapshots);
        }
    };
    push(app, window);
    let app = app.clone();
    let window = window.clone();
    std::thread::spawn(move || {
        for delay in [400, 1500] {
            std::thread::sleep(std::time::Duration::from_millis(delay));
            push(&app, &window);
        }
    });
}

fn toggle_popover(app: &tauri::AppHandle, tray: TrayRect) {
    let guard = app.state::<PopoverGuard>();
    let Some(window) = app.get_webview_window("popover") else {
        ohmyc_desktop_lib::quota_poller::log_line(
            "ui-events.log",
            &format!(
                "{} toggle_popover: popover window GONE",
                chrono::Local::now().to_rfc3339()
            ),
        );
        return;
    };

    // Snapshot current state, drop lock before Tauri calls (avoid reentrancy
    // if WindowEvent::Focused fires synchronously and re-acquires the lock).
    let action = {
        let state = guard.0.lock().unwrap();
        *state
    };

    match action {
        PopoverState::Hidden => {
            let size = window.outer_size().unwrap_or(PhysicalSize::new(360, 440));
            let monitor = window
                .current_monitor()
                .ok()
                .flatten()
                .map(|m| MonitorBounds {
                    x: m.position().x,
                    y: m.position().y,
                    width: m.size().width,
                    height: m.size().height,
                })
                .unwrap_or(MonitorBounds {
                    x: 0,
                    y: 0,
                    width: 1920,
                    height: 1080,
                });

            let pos = position_under_tray(tray, size, monitor);
            ohmyc_desktop_lib::quota_poller::log_line(
                "ui-events.log",
                &format!(
                    "{} toggle_popover: show at {},{} win {}x{} monitor {}x{}@{},{}",
                    chrono::Local::now().to_rfc3339(),
                    pos.x,
                    pos.y,
                    size.width,
                    size.height,
                    monitor.width,
                    monitor.height,
                    monitor.x,
                    monitor.y
                ),
            );
            let _ = window.set_position(pos);
            let _ = window.show();
            let _ = window.set_focus();
            // The hidden webview's JS is suspended, so quota:changed events
            // broadcast while it was hidden never ran there — and the popover
            // never takes OS focus, so no focus-refetch either. Push the
            // current cache on every show so the section is never stale.
            push_quota_cache(app, &window);
            *guard.0.lock().unwrap() = PopoverState::Visible;
        }
        PopoverState::Visible => {
            let _ = window.hide();
            *guard.0.lock().unwrap() = PopoverState::Hidden;
        }
    }
}
