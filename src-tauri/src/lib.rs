//! The Plainly desktop app: tray, global hotkey and double Ctrl+C, the reading
//! card, settings and model management.

mod commands;
mod hotkey;
mod lookup;
mod popup;
mod state;
mod store;
mod tray;
mod trigger;
mod updater;
mod words;

use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;
use te_core::engine::{Backend, Engine};
use te_core::settings::Settings;
use te_win::{ClickOutsideWatcher, DoubleCopyWatcher};

use crate::state::{AppState, Paths};

/// Shows and focuses the main window (settings, models, first run).
pub(crate) fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn init_logging(paths: &Paths) {
    let _ = std::fs::create_dir_all(&paths.logs);
    if let Ok(file) = std::fs::File::create(paths.logs.join("app.log")) {
        let _ = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(Mutex::new(file))
            .try_init();
    }
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    let paths = Paths::resolve(&handle)?;
    init_logging(&paths);
    if webview_unusable(&handle) {
        // Nothing else starts: the message explains, and the app quits after it.
        return Ok(());
    }
    let settings = Settings::load(&paths.settings);
    if paths.models != paths.old_models {
        let moved = te_core::models::move_models(&paths.old_models, &paths.models);
        if moved > 0 {
            tracing::info!(
                "moved {moved} model(s) next to the app: {}",
                paths.models.display()
            );
        }
    }

    let mut engine = Engine::new(Backend::None);
    engine.set_spawn_hook(|pid| {
        if let Err(e) = te_win::kill_with_app(pid) {
            tracing::warn!("couldn't tie the model process to the app: {e}");
        }
    });

    let click_app = handle.clone();
    let focus_app = handle.clone();
    let click_watcher = ClickOutsideWatcher::start(
        move || {
            let app = click_app.clone();
            let _ = click_app.run_on_main_thread(move || popup::clicked_elsewhere(&app));
        },
        move || popup::focus_card(&focus_app),
    );

    let dictionary = te_core::dictionary::Dictionary::open(&paths.dictionary)
        .map_err(|e| tracing::warn!("dictionary unavailable: {e}"))
        .ok();
    let history = te_core::history::History::open(&paths.history);
    app.manage(AppState {
        paths,
        started: std::time::Instant::now(),
        settings: Mutex::new(settings.clone()),
        engine: Arc::new(tokio::sync::Mutex::new(engine)),
        task: Mutex::new(None),
        request_id: AtomicU64::new(0),
        last: Mutex::new(None),
        ai_task: Mutex::new((0, popup::AiTask::Explain, None)),
        popup: Mutex::new(None),
        card_size: Mutex::new(popup::INITIAL_SIZE),
        focused: AtomicBool::new(false),
        paused: AtomicBool::new(false),
        license: Mutex::new(te_win::License::Full),
        hotkey: Mutex::new(None),
        click_watcher,
        download: Mutex::new(None),
        dictionary: Mutex::new(dictionary),
        web_url: Mutex::new(None),
        lookup_hotkey: Mutex::new(None),
        last_app: Mutex::new(None),
        history: Mutex::new(history),
    });

    // The windows are created only now (`"create": false` in tauri.conf.json), once the
    // state exists: a page that calls a command while starting up must never find the app
    // half set up (that panicked on a slow WebView2 start: "state() called before manage()").
    for window in handle.config().app.windows.clone() {
        tauri::WebviewWindowBuilder::from_config(&handle, &window)?.build()?;
    }

    popup::prepare(&handle);
    lookup::prepare(&handle);
    if let Err(e) = hotkey::apply(&handle, &settings.hotkey) {
        tracing::warn!("couldn't register {}: {e}", settings.hotkey);
    }
    if let Err(e) = hotkey::apply_lookup(&handle, &settings.lookup_hotkey) {
        tracing::warn!("couldn't register {}: {e}", settings.lookup_hotkey);
    }

    let copy_app = handle.clone();
    if let Err(e) = DoubleCopyWatcher::start(move |text| {
        let app = copy_app.clone();
        let _ = copy_app.run_on_main_thread(move || trigger::on_double_copy(&app, text));
    }) {
        tracing::warn!("double Ctrl+C won't work: {e}");
    }

    // Off the UI thread: in a Store package both ask Windows and wait for its answer. The
    // licence is read again every hour, so a trial that ends while the app runs is noticed.
    let store_app = handle.clone();
    std::thread::spawn(move || {
        store::apply_start_with_windows(&store_app);
        if store::packaged() {
            loop {
                store::check_license(&store_app);
                std::thread::sleep(std::time::Duration::from_secs(60 * 60));
            }
        }
    });

    tray::create(&handle)?;
    spawn_idle_unloader(handle.clone());
    spawn_shortcut_retry(handle.clone());

    let launched_at_login = store::launched_at_login();
    if !settings.first_run_done || !launched_at_login {
        show_main(&handle);
    }

    // The Windows CI smoke test waits for this line.
    let state = handle.state::<AppState>();
    tracing::info!(
        version = %handle.package_info().version,
        engine_found = state.paths.llama_server.is_file(),
        dictionary = state.dictionary.lock().is_ok_and(|d| d.is_some()),
        hotkey_registered = state.hotkey.lock().is_ok_and(|h| h.is_some()),
        packaged = store::packaged(),
        models = %state.paths.models.display(),
        "Plainly started"
    );
    updater::init(&handle);
    Ok(())
}

/// Keeps trying a shortcut that couldn't be registered. Right after an update or a restart,
/// the copy of the app that is closing can still hold it for a moment, and a single try at
/// startup then left the shortcut dead until the next restart.
fn spawn_shortcut_retry(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut told = false;
        loop {
            let state = app.state::<AppState>();
            // Every second while starting (the person shouldn't notice), then every 5.
            let starting = state.started.elapsed() < hotkey::GRACE;
            tokio::time::sleep(Duration::from_secs(if starting { 1 } else { 5 })).await;
            let settings = state.settings();
            let mut changed = false;
            if state.hotkey.lock().expect("hotkey lock").is_none()
                && hotkey::apply(&app, &settings.hotkey).is_ok()
            {
                tracing::info!("registered {} on a later try", settings.hotkey);
                changed = true;
            }
            if !settings.lookup_hotkey.trim().is_empty()
                && state
                    .lookup_hotkey
                    .lock()
                    .expect("lookup hotkey lock")
                    .is_none()
                && hotkey::apply_lookup(&app, &settings.lookup_hotkey).is_ok()
            {
                tracing::info!("registered {} on a later try", settings.lookup_hotkey);
                changed = true;
            }
            // The main window's notice goes away, or (once, after the grace period)
            // appears: only then is the shortcut really taken.
            let taken = hotkey::status(&state) == hotkey::Status::Taken;
            if changed || (taken && !told) {
                told = taken;
                let _ = app.emit_to("main", "te://settings", ());
            }
        }
    });
}

/// An old or missing WebView2 (a PC behind on Windows Update) draws a half-broken app, so
/// the app says what to do and quits instead. Returns true when it does.
fn webview_unusable(app: &AppHandle) -> bool {
    if !cfg!(windows) {
        return false;
    }
    let found = match tauri::webview_version() {
        Ok(v) if !te_core::webview::too_old(&v) => return false,
        Ok(v) => Some(v),
        Err(_) => None,
    };
    tracing::warn!("WebView2 is too old or missing: {found:?}");
    let min = te_core::webview::MIN_VERSION;
    let message = match &found {
        Some(v) => format!(
            "Plainly needs a newer Microsoft Edge WebView2, the part of Windows that draws its \
             windows. This computer has version {v}; Plainly needs {min} or newer.\n\nRun \
             Windows Update, then open Plainly again."
        ),
        None => "Plainly needs Microsoft Edge WebView2, the part of Windows that draws its \
                 windows, and it isn't on this computer.\n\nRun Windows Update, then open \
                 Plainly again."
            .to_string(),
    };
    let handle = app.clone();
    // The native dialog waits for an answer; never on the main thread.
    std::thread::spawn(move || {
        use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
        use tauri_plugin_opener::OpenerExt;
        let update = handle
            .dialog()
            .message(message)
            .title("Plainly needs a Windows update")
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::OkCancelCustom(
                "Open Windows Update".into(),
                "Close".into(),
            ))
            .blocking_show();
        if update {
            let _ = handle
                .opener()
                .open_url("ms-settings:windowsupdate", None::<&str>);
        }
        handle.exit(0);
    });
    true
}

/// Frees the model's memory after the configured idle time.
fn spawn_idle_unloader(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(30)).await;
            let state = app.state::<AppState>();
            let minutes = state.settings().idle_unload_minutes;
            if minutes == 0 {
                continue;
            }
            // Busy (a request is streaming): it isn't idle.
            let Ok(mut engine) = state.engine.try_lock() else {
                continue;
            };
            if engine.is_loaded()
                && engine.idle_for() > Duration::from_secs(u64::from(minutes) * 60)
            {
                tracing::info!("unloading the model after {minutes} idle minutes");
                engine.unload().await;
            }
        }
    });
}

/// Writes a panic's message and backtrace straight to `logs/panic.log` before the process
/// aborts (release builds abort on panic, and that can happen before logging starts).
fn install_panic_log() {
    let Some(base) = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("HOME")) else {
        return;
    };
    let dir = std::path::PathBuf::from(base)
        .join("dev.omikhan.textexplainer")
        .join("logs");
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = std::fs::create_dir_all(&dir);
        let backtrace = std::backtrace::Backtrace::force_capture();
        let _ = std::fs::write(dir.join("panic.log"), format!("{info}\n\n{backtrace}\n"));
        default(info);
    }));
}

pub fn run() {
    install_panic_log();
    te_core::tls_init();
    tauri::Builder::default()
        // A second launch just opens the running app's window.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            show_main(app)
        }))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(hotkey::handle)
                .build(),
        )
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--autostart"]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(setup)
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::app_info,
            commands::download_model,
            commands::cancel_download,
            commands::delete_model,
            commands::unload_model,
            commands::popup_resize,
            commands::popup_drag,
            commands::set_card_size,
            commands::popup_close,
            commands::set_level,
            commands::explain_now,
            commands::set_ai_task,
            commands::web_show,
            commands::web_hide,
            commands::validate_source,
            commands::find_models,
            commands::web_open_in_browser,
            commands::copy_text,
            commands::explain_text,
            commands::open_main,
            commands::check_license,
            commands::open_logs,
            commands::open_url,
            commands::validate_hotkey,
            commands::set_paused,
            commands::tiers,
            commands::look_up,
            commands::lookup_hide,
            commands::last_app,
            commands::validate_app,
            words::save_word,
            words::remove_word,
            words::is_saved,
            words::list_words,
            words::list_history,
            words::clear_history,
            words::export_words,
            words::speak,
            words::word_book_on_disk,
            commands::check_updates,
        ])
        .on_window_event(|window, event| match event {
            // Closing a window only hides it: the app keeps running in the tray, and the card
            // and the Look up box are made once at start, so a closed (destroyed) one would
            // never open again (Alt+F4 on the Look up box did that).
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                match window.label() {
                    lookup::LABEL => {
                        lookup::hide(window.app_handle());
                    }
                    popup::LABEL => popup::close(window.app_handle()),
                    _ => {
                        let _ = window.hide();
                    }
                }
            }
            // Clicking elsewhere hides the Look up box.
            WindowEvent::Focused(false) if window.label() == lookup::LABEL => {
                lookup::hide(window.app_handle());
            }
            _ => {}
        })
        .run(tauri::generate_context!())
        .expect("error while running Plainly");
}
