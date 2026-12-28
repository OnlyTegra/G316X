#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod backend;
mod effects;
mod file_dialog;
mod hid_backend;
mod ipc;
mod layout;
mod logger;
mod state;
mod tray;
mod win_platform;

use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tao::dpi::LogicalSize;
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use wry::http::{header, Request, Response, StatusCode};
use wry::{WebContext, WebView, WebViewBuilder};

use crate::backend::RgbBackendService;
use crate::ipc::{IpcController, IpcSideEffect};
use crate::state::KeyboardState;
use crate::tray::{TrayCommand, TrayService};

pub const APP_WINDOW_TITLE: &str = concat!("Logitech G316 X 98 v", env!("CARGO_PKG_VERSION"));

const POLL_INTERVAL: Duration = Duration::from_millis(50);

enum UserEvent {
    Tray(TrayCommand),
    Ipc(String),
    Wake,
}

fn webview_data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .filter(|v| !v.is_empty())
        .map(|p| PathBuf::from(p).join("g316x_rgb").join("webview2"))
        .unwrap_or_else(|| std::env::temp_dir().join("g316x_rgb_webview2"));

    if let Err(err) = std::fs::create_dir_all(&base) {
        logger::warn(
            "main",
            &format!(
                "Impossibile creare directory dati WebView2 '{}': {err}",
                base.display()
            ),
        );
    }

    base
}

fn serve_embedded_asset(req: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let path = req.uri().path();
    let (status, content_type, body): (StatusCode, &str, Cow<'static, [u8]>) = match path {
        "/" | "/index.html" => (
            StatusCode::OK,
            "text/html; charset=utf-8",
            Cow::Borrowed(include_str!("../ui/index.html").as_bytes()),
        ),
        "/style.css" => (
            StatusCode::OK,
            "text/css; charset=utf-8",
            Cow::Borrowed(include_str!("../ui/style.css").as_bytes()),
        ),
        "/app.js" => (
            StatusCode::OK,
            "application/javascript; charset=utf-8",
            Cow::Borrowed(include_str!("../ui/app.js").as_bytes()),
        ),
        "/dashboard.js" => (
            StatusCode::OK,
            "application/javascript; charset=utf-8",
            Cow::Borrowed(include_str!("../ui/dashboard.js").as_bytes()),
        ),
        "/lights.js" => (
            StatusCode::OK,
            "application/javascript; charset=utf-8",
            Cow::Borrowed(include_str!("../ui/lights.js").as_bytes()),
        ),
        "/settings.js" => (
            StatusCode::OK,
            "application/javascript; charset=utf-8",
            Cow::Borrowed(include_str!("../ui/settings.js").as_bytes()),
        ),
        "/i18n.js" => (
            StatusCode::OK,
            "application/javascript; charset=utf-8",
            Cow::Borrowed(include_str!("../ui/i18n.js").as_bytes()),
        ),
        _ => (
            StatusCode::NOT_FOUND,
            "text/plain; charset=utf-8",
            Cow::Borrowed(b"404 Not Found"),
        ),
    };

    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, content_type)
        .body(body)
        .unwrap_or_else(|_| Response::new(Cow::Borrowed(b"Internal Server Error")))
}

fn sanitize_js_json(json: &str) -> String {
    json.replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

fn push_layout(webview: &WebView) {
    let json = sanitize_js_json(&IpcController::build_layout_json());
    let script = format!("window.__g316xOnLayout && window.__g316xOnLayout({json});");
    if let Err(err) = webview.evaluate_script(&script) {
        logger::warn("UI", &format!("Errore push layout WebView: {err}"));
    }
}

fn push_state(webview: &WebView, ipc: &IpcController) {
    let json = sanitize_js_json(&ipc.build_state_json());
    let script = format!("window.__g316xOnState && window.__g316xOnState({json});");
    if let Err(err) = webview.evaluate_script(&script) {
        logger::warn("UI", &format!("Errore push stato WebView: {err}"));
    }
}

fn perform_shutdown(
    shutdown_done: &mut bool,
    tray_service: &mut TrayService,
    rgb_service: &mut RgbBackendService,
) {
    if *shutdown_done {
        return;
    }
    *shutdown_done = true;

    logger::info("main", "Avvio chiusura pulita: arresto TrayService...");
    tray_service.shutdown();
    logger::info(
        "main",
        "Arresto RgbBackendService e rilascio illuminazione tastiera...",
    );
    rgb_service.shutdown();
    logger::info("main", "Chiusura pulita completata.");
}

fn main() {
    let log_path = logger::init();
    logger::install_panic_hook();

    let raw_args: Vec<String> = std::env::args().collect();
    let launch_opts = tray::parse_launch_args();

    let exe_str = match std::env::current_exe() {
        Ok(p) => p.display().to_string(),
        Err(err) => format!("<errore: {err}>"),
    };
    let cwd_str = match std::env::current_dir() {
        Ok(p) => p.display().to_string(),
        Err(err) => format!("<errore: {err}>"),
    };
    logger::info(
        "main",
        &format!(
            "Avvio applicazione | args={:?} | minimized={} | exe='{}' | cwd='{}' | log='{}'",
            raw_args,
            launch_opts.minimized,
            exe_str,
            cwd_str,
            log_path.display()
        ),
    );

    let config_path = KeyboardState::default_config_path();
    let mut initial_state = KeyboardState::new();
    let mut startup_notice = None;
    let config_exists = config_path.exists();
    logger::info(
        "main",
        &format!(
            "Controllo file configurazione '{}' (exists={config_exists})",
            config_path.display()
        ),
    );

    if config_exists {
        logger::info(
            "main",
            &format!("Caricamento configurazione da '{}'...", config_path.display()),
        );
        let load_start = Instant::now();
        match initial_state.load_from_file(&config_path) {
            Ok(()) => {
                let elapsed_ms = load_start.elapsed().as_secs_f64() * 1000.0;
                logger::info(
                    "main",
                    &format!(
                        "Configurazione caricata con successo in {elapsed_ms:.2} ms da '{}'",
                        config_path.display()
                    ),
                );
                startup_notice = Some(format!(
                    "Configurazione caricata da {}",
                    config_path.display()
                ));
            }
            Err(err) => {
                let elapsed_ms = load_start.elapsed().as_secs_f64() * 1000.0;
                logger::warn(
                    "main",
                    &format!(
                        "Caricamento configurazione fallito dopo {elapsed_ms:.2} ms: {err}; ripristino stato predefinito."
                    ),
                );
                initial_state = KeyboardState::new();
                startup_notice = Some(format!("Caricamento configurazione fallito: {err}"));
            }
        }
    }

    let shared_state = Arc::new(Mutex::new(initial_state));
    logger::info("main", "Avvio RgbBackendService...");
    let mut hid_service = RgbBackendService::start(Arc::clone(&shared_state));
    let (running_flag, exited_flag) = hid_service.signal_handles();
    win_platform::install_ctrl_c_handler(running_flag, exited_flag);
    logger::info("main", "RgbBackendService avviato.");

    logger::info("main", "Avvio TrayService...");
    let mut tray_service = tray::TrayService::start();
    let tray_active = tray_service.is_active();
    logger::info(
        "main",
        &format!("TrayService avviato (active={tray_active})."),
    );

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let start_hidden = launch_opts.minimized && tray_active;
    let startup_mode = if launch_opts.minimized {
        if tray_active {
            "hidden-in-tray"
        } else {
            "minimized"
        }
    } else {
        "normal"
    };
    logger::info(
        "main",
        &format!("Modalita' avvio finestra: {startup_mode}"),
    );

    let window = match WindowBuilder::new()
        .with_title(APP_WINDOW_TITLE)
        .with_inner_size(LogicalSize::new(1260.0, 780.0))
        .with_min_inner_size(LogicalSize::new(980.0, 620.0))
        .with_visible(!start_hidden)
        .build(&event_loop)
    {
        Ok(win) => win,
        Err(err) => {
            logger::error("main", &format!("Errore creazione finestra tao: {err}"));
            let mut shutdown_done = false;
            perform_shutdown(&mut shutdown_done, &mut tray_service, &mut hid_service);
            return;
        }
    };

    if launch_opts.minimized && !tray_active {
        window.set_minimized(true);
    }

    #[cfg(windows)]
    {
        use tao::platform::windows::WindowExtWindows;
        let hwnd = window.hwnd();
        let tray_proxy = proxy.clone();
        tray_service.attach_main_window(
            hwnd,
            Some(Box::new(move |cmd| {
                let _ = tray_proxy.send_event(UserEvent::Tray(cmd));
            })),
        );
    }

    let data_dir = webview_data_dir();
    logger::info(
        "main",
        &format!("Directory dati WebView2: '{}'", data_dir.display()),
    );
    let mut web_context = WebContext::new(Some(data_dir));

    let ipc_proxy = proxy.clone();
    let webview = match WebViewBuilder::new_with_web_context(&mut web_context)
        .with_background_color((12, 15, 22, 255))
        .with_custom_protocol("g316x".into(), |_id, req| serve_embedded_asset(&req))
        .with_ipc_handler(move |req| {
            let _ = ipc_proxy.send_event(UserEvent::Ipc(req.into_body()));
        })
        .with_navigation_handler(|url| {
            url.starts_with("g316x://")
                || url.starts_with("http://g316x.localhost")
                || url.starts_with("https://g316x.localhost")
        })
        .with_url("g316x://localhost/")
        .build(&window)
    {
        Ok(wv) => wv,
        Err(err) => {
            logger::error("main", &format!("Errore creazione WebView2: {err}"));
            let mut shutdown_done = false;
            perform_shutdown(&mut shutdown_done, &mut tray_service, &mut hid_service);
            return;
        }
    };

    let wake_proxy = proxy.clone();
    let mut ipc = IpcController::new(
        shared_state,
        config_path,
        startup_notice,
        Arc::new(move || {
            let _ = wake_proxy.send_event(UserEvent::Wake);
        }),
    );

    let mut window_hidden = start_hidden;
    let mut shutdown_done = false;

    logger::info("main", "Avvio event loop tao/wry...");
    event_loop.run(move |event, _, control_flow| {
        match event {
            Event::UserEvent(UserEvent::Ipc(raw)) => {
                match ipc.handle_raw_message(&raw) {
                    IpcSideEffect::PushLayout => {
                        push_layout(&webview);
                        push_state(&webview, &ipc);
                    }
                    IpcSideEffect::MinimizeToTray => {
                        ipc.flush_auto_save();
                        if tray_service.is_active() {
                            window.set_visible(false);
                            tray_service.hide_main_window();
                            window_hidden = true;
                            logger::info("UI", "Finestra ridotta a icona nella system tray (IPC)");
                        } else {
                            window.set_minimized(true);
                            logger::warn("UI", "System tray non attiva: finestra minimizzata nella taskbar (IPC)");
                        }
                    }
                    IpcSideEffect::ExitApp => {
                        ipc.flush_auto_save();
                        logger::info("UI", "Richiesta uscita da interfaccia web (IPC)");
                        perform_shutdown(&mut shutdown_done, &mut tray_service, &mut hid_service);
                        *control_flow = ControlFlow::Exit;
                    }
                    IpcSideEffect::None => {
                        push_state(&webview, &ipc);
                    }
                }
            }
            Event::UserEvent(UserEvent::Tray(TrayCommand::ShowWindow)) => {
                window_hidden = false;
                window.set_visible(true);
                window.set_minimized(false);
                window.set_focus();
                logger::info("UI", "Finestra ripristinata dalla system tray");
                push_state(&webview, &ipc);
            }
            Event::UserEvent(UserEvent::Tray(TrayCommand::ExitApp)) => {
                ipc.flush_auto_save();
                logger::info("UI", "Ricevuto comando di uscita dalla system tray");
                perform_shutdown(&mut shutdown_done, &mut tray_service, &mut hid_service);
                *control_flow = ControlFlow::Exit;
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if !tray_service.is_exit_requested() && tray_service.is_active() {
                    ipc.flush_auto_save();
                    window.set_visible(false);
                    tray_service.hide_main_window();
                    window_hidden = true;
                    logger::info("UI", "Window hidden to system tray (CloseRequested)");
                } else {
                    ipc.flush_auto_save();
                    logger::info("UI", "Ricevuto WindowEvent::CloseRequested");
                    perform_shutdown(&mut shutdown_done, &mut tray_service, &mut hid_service);
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            } => {
                if !window_hidden && window.is_minimized() && tray_service.is_active() {
                    ipc.flush_auto_save();
                    window.set_visible(false);
                    tray_service.hide_main_window();
                    window_hidden = true;
                    logger::info("UI", "Finestra minimizzata: nascosta nella system tray");
                }
            }
            Event::UserEvent(UserEvent::Wake)
            | Event::NewEvents(StartCause::ResumeTimeReached { .. }) => {
                ipc.poll_auto_save();
                let dialog_finished = ipc.poll_file_dialog();

                while let Some(cmd) = tray_service.try_recv_command() {
                    match cmd {
                        TrayCommand::ShowWindow => {
                            window_hidden = false;
                            window.set_visible(true);
                            window.set_minimized(false);
                            window.set_focus();
                            logger::info("UI", "Finestra ripristinata da coda tray");
                        }
                        TrayCommand::ExitApp => {
                            ipc.flush_auto_save();
                            logger::info("UI", "Ricevuto ExitApp da coda tray");
                            perform_shutdown(
                                &mut shutdown_done,
                                &mut tray_service,
                                &mut hid_service,
                            );
                            *control_flow = ControlFlow::Exit;
                            return;
                        }
                    }
                }

                if !window_hidden || dialog_finished {
                    push_state(&webview, &ipc);
                }
            }
            Event::MainEventsCleared => {
                *control_flow = if !window_hidden || ipc.is_file_op_busy() {
                    ControlFlow::WaitUntil(Instant::now() + POLL_INTERVAL)
                } else {
                    ControlFlow::Wait
                };
            }
            Event::LoopDestroyed => {
                ipc.flush_auto_save();
                perform_shutdown(&mut shutdown_done, &mut tray_service, &mut hid_service);
            }
            _ => {}
        }
    });
}
