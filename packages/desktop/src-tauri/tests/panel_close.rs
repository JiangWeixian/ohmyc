// AppKit and the real Wry event loop must run on the process main thread.
#[cfg(target_os = "macos")]
fn main() {
    use ohmyc_desktop_lib::assistant::panel::geometry::{default_anchor, frame_for, WorkArea};
    use ohmyc_desktop_lib::assistant::{panel, AssistantSurface};
    use tauri::{test, RunEvent};

    let mut context = test::mock_context(test::noop_assets());
    context.config_mut().identifier = "com.ohmyc.test.panel-close".into();
    context.config_mut().app.macos_private_api = true;
    let app = tauri::Builder::default().build(context).unwrap();
    let work = WorkArea {
        x: 0.0,
        y: 0.0,
        width: 1440.0,
        height: 900.0,
    };
    let frame = frame_for(default_anchor(work), AssistantSurface::Mini, 0, work);
    let mut closed = 0;
    app.run(move |app, event| match event {
        RunEvent::Ready => panel::open_window(app, frame).unwrap().destroy().unwrap(),
        // Wry drops the webview *after* the Destroyed event. Wait for the
        // last window to be removed before reusing the panel's label.
        RunEvent::ExitRequested { api, code: None, .. } => {
            closed += 1;
            if closed == 1 {
                api.prevent_exit();
                panel::open_window(app, frame).unwrap().destroy().unwrap();
            }
        }
        RunEvent::Exit => assert_eq!(closed, 2),
        _ => {}
    });
}

#[cfg(not(target_os = "macos"))]
fn main() {}
