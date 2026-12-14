#![windows_subsystem = "windows"]

mod app;
mod assets;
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

    Application::new().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(980.), px(680.)), cx);
        let bridge_for_view = Arc::clone(&bridge);
        let bridge_for_close = Arc::clone(&bridge);
        let target_on_open = launch_target.clone();

        if let Ok(handle) = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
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
                window.on_window_should_close(cx, move |_, _| {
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
