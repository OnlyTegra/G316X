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
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tao::dpi::LogicalSize;
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use wry::http::{header, Request, Response, StatusCode};
use wry::{WebContext, WebView, WebViewBuilder};

use crate::backend::{RenderTelemetry, RgbBackendService};
use crate::ipc::{IpcController, IpcSideEffect};
use crate::state::KeyboardState;
use crate::tray::{TrayCommand, TrayService};

pub const APP_WINDOW_TITLE: &str = concat!("Logitech G316 X 98 v", env!("CARGO_PKG_VERSION"));

const FRAME_POLL_INTERVAL: Duration = Duration::from_millis(33);
const STATE_HEARTBEAT_INTERVAL: Duration = Duration::from_secs(1);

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

fn push_frame_if_changed(webview: &WebView, ipc: &mut IpcController, force: bool) {
    if let Some(raw_json) = ipc.build_frame_json_if_changed(force) {
        let json = sanitize_js_json(&raw_json);
        let script = format!("window.__g316xOnFrame && window.__g316xOnFrame({json});");
        if let Err(err) = webview.evaluate_script(&script) {
            logger::warn("UI", &format!("Errore push frame WebView: {err}"));
        }
    }
}

fn perform_shutdown(
    shutdown_done: &mut bool,
    shutdown_complete: &Arc<AtomicBool>,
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
    logger::flush();
    shutdown_complete.store(true, Ordering::Release);
}

fn main() {
    let raw_args: Vec<String> = std::env::args().collect();
    if raw_args.iter().any(|a| a == "--probe-lightbar-sdk") {
        let mut hold_ms: u64 = 0;
        for i in 0..raw_args.len() {
            if raw_args[i] == "--hold-ms" {
                if let Some(val) = raw_args.get(i + 1) {
                    hold_ms = val.parse::<u64>().unwrap_or(0);
                }
            } else if let Some(val) = raw_args[i].strip_prefix("--hold-ms=") {
                hold_ms = val.parse::<u64>().unwrap_or(0);
            }
        }
        let code = backend::sdk_probe::run_lightbar_sdk_probe(hold_ms);
        std::process::exit(code);
    }

    let log_path = logger::init();
    logger::install_panic_hook();

    let _single_instance = match win_platform::SingleInstanceGuard::acquire() {
        Ok(guard) => guard,
        Err(()) => {
            logger::warn(
                "main",
                "Un'altra istanza di Logitech G316 X 98 RGB e' gia' in esecuzione. Uscita.",
            );
            logger::flush();
            return;
        }
    };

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

    let initial_backend_pref = initial_state.backend_preference();
    let initial_lang = initial_state.language().to_string();
    tray::set_tray_language(&initial_lang);

    let telemetry = Arc::new(RenderTelemetry::new(60));
    let shared_state = Arc::new(Mutex::new(initial_state));
    logger::info("main", "Avvio RgbBackendService...");
    let mut hid_service = RgbBackendService::start_with_preference(
        Arc::clone(&shared_state),
        initial_backend_pref,
        Arc::clone(&telemetry),
    );
    if let Ok(mut g) = shared_state.lock() {
        g.set_backend_kind(hid_service.backend_kind());
    }
    let (running_flag, exited_flag) = hid_service.signal_handles();
    win_platform::install_ctrl_c_handler(running_flag, exited_flag);
    logger::info("main", "RgbBackendService avviato.");

    let shutdown_complete = Arc::new(AtomicBool::new(false));
    logger::info("main", "Avvio TrayService...");
    let mut tray_service = tray::TrayService::start_with_shutdown_flag(Arc::clone(&shutdown_complete));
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
            perform_shutdown(
                &mut shutdown_done,
                &shutdown_complete,
                &mut tray_service,
                &mut hid_service,
            );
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
            perform_shutdown(
                &mut shutdown_done,
                &shutdown_complete,
                &mut tray_service,
                &mut hid_service,
            );
            return;
        }
    };

    let wake_proxy = proxy.clone();
    let mut ipc = IpcController::new(
        Arc::clone(&shared_state),
        Arc::clone(&telemetry),
        config_path,
        startup_notice,
        Arc::new(move || {
            let _ = wake_proxy.send_event(UserEvent::Wake);
        }),
    );

    let mut window_hidden = start_hidden;
    let mut shutdown_done = false;
    let mut last_state_heartbeat = Instant::now();

    logger::info("main", "Avvio event loop tao/wry...");
    event_loop.run(move |event, _, control_flow| {
        match event {
            Event::UserEvent(UserEvent::Ipc(raw)) => {
                match ipc.handle_raw_message(&raw) {
                    IpcSideEffect::PushLayout => {
                        push_layout(&webview);
                        push_state(&webview, &ipc);
                        push_frame_if_changed(&webview, &mut ipc, true);
                        last_state_heartbeat = Instant::now();
                    }
                    IpcSideEffect::SwitchBackend(pref) => {
                        logger::info(
                            "main",
                            &format!("Switch live backend RGB verso {pref:?}..."),
                        );
                        hid_service.shutdown();
                        hid_service = RgbBackendService::start_with_preference(
                            Arc::clone(&shared_state),
                            pref,
                            Arc::clone(&telemetry),
                        );
                        if let Ok(mut g) = shared_state.lock() {
                            g.set_backend_kind(hid_service.backend_kind());
                        }
                        push_state(&webview, &ipc);
                        last_state_heartbeat = Instant::now();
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
                        perform_shutdown(
                            &mut shutdown_done,
                            &shutdown_complete,
                            &mut tray_service,
                            &mut hid_service,
                        );
                        *control_flow = ControlFlow::Exit;
                    }
                    IpcSideEffect::None => {
                        push_state(&webview, &ipc);
                        push_frame_if_changed(&webview, &mut ipc, false);
                        last_state_heartbeat = Instant::now();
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
                push_frame_if_changed(&webview, &mut ipc, true);
                last_state_heartbeat = Instant::now();
            }
            Event::UserEvent(UserEvent::Tray(TrayCommand::ExitApp)) => {
                ipc.flush_auto_save();
                logger::info("UI", "Ricevuto comando di uscita dalla system tray");
                perform_shutdown(
                    &mut shutdown_done,
                    &shutdown_complete,
                    &mut tray_service,
                    &mut hid_service,
                );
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
                    perform_shutdown(
                        &mut shutdown_done,
                        &shutdown_complete,
                        &mut tray_service,
                        &mut hid_service,
                    );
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
                                &shutdown_complete,
                                &mut tray_service,
                                &mut hid_service,
                            );
                            *control_flow = ControlFlow::Exit;
                            return;
                        }
                    }
                }

                if dialog_finished || (!window_hidden && last_state_heartbeat.elapsed() >= STATE_HEARTBEAT_INTERVAL) {
                    push_state(&webview, &ipc);
                    last_state_heartbeat = Instant::now();
                }
                if !window_hidden && ipc.needs_live_frames() {
                    push_frame_if_changed(&webview, &mut ipc, false);
                }
            }
            Event::MainEventsCleared => {
                *control_flow = if !window_hidden {
                    let interval = if ipc.needs_live_frames() {
                        FRAME_POLL_INTERVAL
                    } else {
                        STATE_HEARTBEAT_INTERVAL
                    };
                    ControlFlow::WaitUntil(Instant::now() + interval)
                } else if ipc.is_file_op_busy() {
                    ControlFlow::WaitUntil(Instant::now() + STATE_HEARTBEAT_INTERVAL)
                } else {
                    ControlFlow::Wait
                };
            }
            Event::LoopDestroyed => {
                ipc.flush_auto_save();
                perform_shutdown(
                    &mut shutdown_done,
                    &shutdown_complete,
                    &mut tray_service,
                    &mut hid_service,
                );
            }
            _ => {}
        }
    });
}
