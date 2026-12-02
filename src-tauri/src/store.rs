//! The Microsoft Store build (an MSIX package, `docs/STORE_PLAN.md`): Start with Windows goes
//! through the package's startup task (a packaged app's Run key is ignored), and the free
//! trial's licence decides whether the shortcut works. A GitHub install takes the plain
//! paths: the autostart plugin's Run key, and no licence at all.

use std::sync::OnceLock;

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_autostart::ManagerExt as _;
use te_win::License;

use crate::state::AppState;

/// Shown when the person turns Start with Windows on but Windows has it switched off (only
/// they can switch it back on, in Windows' own settings).
const STARTUP_OFF_IN_WINDOWS: &str =
    "Windows has Plainly's start-up turned off. Turn it on in Settings, Apps, Startup.";

/// Whether this copy runs from a Store package (asked once: it can't change while running).
pub fn packaged() -> bool {
    static PACKAGED: OnceLock<bool> = OnceLock::new();
    *PACKAGED.get_or_init(te_win::is_packaged)
}

/// Windows started the app at sign-in: the main window stays in the tray.
pub fn launched_at_login() -> bool {
    std::env::args().any(|a| a == "--autostart")
        || (packaged() && te_win::started_by_startup_task())
}

/// Makes Windows start the app at sign-in, or not. In a package this can fail to turn on
/// (the person or a policy turned it off in Windows), and the caller shows why.
pub fn set_start_with_windows(app: &AppHandle, enabled: bool) -> Result<(), String> {
    if packaged() {
        let on = te_win::set_startup_task(enabled).map_err(|e| e.to_string())?;
        tracing::info!(on, "startup task");
        return if enabled && !on {
            Err(STARTUP_OFF_IN_WINDOWS.into())
        } else {
            Ok(())
        };
    }
    let autostart = app.autolaunch();
    let result = if enabled {
        autostart.enable()
    } else if autostart.is_enabled().unwrap_or(false) {
        autostart.disable()
    } else {
        Ok(())
    };
    // The Run key rarely fails; the switch keeps what the person chose either way.
    if let Err(e) = result {
        tracing::warn!("couldn't update Start with Windows: {e}");
    }
    Ok(())
}

/// At start. A GitHub install writes its Run key again, so the entry always points at this
/// program file (it was text-explainer.exe until 16 October 2026). A package never turns
/// its startup task on by itself: the switch shows what Windows has (off until the person
/// turns it on, or after they turn it off in Task Manager).
pub fn apply_start_with_windows(app: &AppHandle) {
    let state = app.state::<AppState>();
    if !packaged() {
        let _ = set_start_with_windows(app, state.settings().start_with_windows);
        return;
    }
    let on = match te_win::startup_task_enabled() {
        Ok(on) => {
            // The Store smoke test (scripts/smoke-msix.ps1) waits for this line.
            tracing::info!(on, "startup task read");
            on
        }
        Err(e) => {
            tracing::warn!("couldn't read the startup task: {e}");
            return;
        }
    };
    let mut settings = state.settings();
    if settings.start_with_windows != on {
        settings.start_with_windows = on;
        if let Err(e) = settings.save(&state.paths.settings) {
            tracing::warn!("couldn't save Start with Windows: {e}");
        }
        *state.settings.lock().expect("settings lock") = settings;
        let _ = app.emit_to("main", "te://settings", ());
    }
}

/// Reads the Store licence (a package only), keeps it, and tells the main window. Once the
/// trial is over the main window opens on the way to buy it.
pub fn check_license(app: &AppHandle) -> License {
    let license = if packaged() {
        te_win::store_license().unwrap_or_else(|e| {
            // Never lock someone out because Windows couldn't answer.
            tracing::warn!("couldn't read the Store licence: {e}");
            License::Full
        })
    } else {
        License::Full
    };
    // Hourly, and the Store smoke test waits for it.
    tracing::info!(?license, "Store licence read");
    let state = app.state::<AppState>();
    let before = std::mem::replace(&mut *state.license.lock().expect("license lock"), license);
    if before != license {
        let _ = app.emit_to("main", "te://settings", ());
        if license == License::TrialEnded {
            crate::show_main(app);
        }
    }
    license
}

/// The trial is over: instead of opening the card, the shortcut opens the main window, which
/// says so and offers the Store page. Returns true when it did.
pub fn blocked_by_trial(app: &AppHandle) -> bool {
    let ended = *app
        .state::<AppState>()
        .license
        .lock()
        .expect("license lock")
        == License::TrialEnded;
    if ended {
        crate::show_main(app);
    }
    ended
}
