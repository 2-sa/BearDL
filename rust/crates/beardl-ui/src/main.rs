#![windows_subsystem = "windows"]

mod app;
mod assets;
mod file_clipboard;
mod i18n;
mod input;
mod rtl;
mod runtime;
mod theme;
mod views;
mod widgets;

use app::BearDlApp;
use beardl_core::ipc::{InstanceAcquireResult, acquire_or_forward, instance_key};
use beardl_core::launch_url::parse_launch_args;
use gpui::{
    App, AppContext, Application, AsyncApp, Bounds, TitlebarOptions, WindowBounds, WindowOptions,
    px, size,
};
use runtime::CoreBridge;
use std::sync::Arc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let launch_target = parse_launch_args(&args);
    let key = instance_key(&args);
    let (_guard, mut ipc_rx) = match acquire_or_forward(&key, launch_target.as_ref()) {
        Ok(InstanceAcquireResult::ForwardedToExisting) => return,
        Ok(InstanceAcquireResult::Primary { guard, rx }) => (Some(guard), Some(rx)),
        Err(_) => (None, None),
    };

    let bridge = Arc::new(CoreBridge::new());
    let initial_settings = bridge.settings();
    let initial_width = initial_settings
        .window_width
        .filter(|w| *w >= 800)
        .map(|w| w.clamp(800, 3840) as f32)
        .unwrap_or(980.0);
    let initial_height = initial_settings
        .window_height
        .filter(|h| *h >= 600)
        .map(|h| h.clamp(600, 2160) as f32)
        .unwrap_or(680.0);
    let start_maximized = initial_settings.window_maximized;

    Application::new().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(initial_width), px(initial_height)), cx);
        let window_bounds = if start_maximized {
            WindowBounds::Maximized(bounds)
        } else {
            WindowBounds::Windowed(bounds)
        };
        let bridge_for_view = Arc::clone(&bridge);
        let bridge_for_close = Arc::clone(&bridge);
        let target_on_open = launch_target.clone();

        if let Ok(handle) = cx.open_window(
            WindowOptions {
                window_bounds: Some(window_bounds),
                titlebar: Some(TitlebarOptions {
                    title: Some("BearDL".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |_, cx| cx.new(move |cx| BearDlApp::new(Arc::clone(&bridge_for_view), cx)),
        ) {
            let _ = handle.update(cx, |app, window, cx| {
                let shutdown_bridge = Arc::clone(&bridge_for_close);
                let entity_for_close = cx.entity();
                window.on_window_should_close(cx, move |win, app_cx| {
                    let should_prompt = entity_for_close.update(app_cx, |state, view_cx| {
                        if state.has_active_downloads() && !state.force_close_confirmed {
                            state.close_confirm_open = true;
                            view_cx.notify();
                            true
                        } else {
                            state.persist_window_geometry(win);
                            false
                        }
                    });
                    if should_prompt {
                        return false;
                    }
                    shutdown_bridge.shutdown();
                    true
                });
                app.observe_window(window, cx);
                window.focus(&app.root_focus);
                if let Some(target) = target_on_open {
                    app.handle_launch_target(target, window, cx);
                }
                window.activate_window();
            });

            if let Some(mut rx) = ipc_rx.take() {
                cx.spawn(async move |cx: &mut AsyncApp| {
                    while let Some(msg) = rx.recv().await {
                        let res = handle.update(cx, |app, window, cx| {
                            if let Some(target) = msg {
                                app.handle_launch_target(target, window, cx);
                            }
                            window.activate_window();
                            cx.activate(true);
                        });
                        if res.is_err() {
                            break;
                        }
                    }
                })
                .detach();
            }
        }

        cx.activate(true);
    });
}
