//! Windows integration: reading the selected text from any app, the clipboard-safe copy
//! fallback, the non-activating popup window, click-outside detection, keeping the model
//! process tied to the app, and system memory.
//!
//! On other platforms the Windows functions return `Error::Unsupported`, so the
//! workspace still builds and tests everywhere.

pub mod placement;

#[cfg(windows)]
mod imp;

pub use placement::{Rect, Side, choose_side, place_lookup, place_on_side};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("not supported on this platform")]
    Unsupported,
    #[error("the clipboard is busy (another app has it open)")]
    ClipboardBusy,
    #[error("Windows error: {0}")]
    Os(String),
}

/// How the text was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    /// UI Automation: no clipboard involved.
    Accessibility,
    /// A simulated Ctrl+C with the clipboard restored afterwards.
    Clipboard,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Selection {
    pub text: String,
    /// The paragraph around the selection (UI Automation only), for single words.
    pub context: Option<String>,
    /// The selection on screen (physical pixels), when the app reports it.
    pub bounds: Option<Rect>,
    pub method: Method,
}

/// The person moving or resizing a window with Windows' own dragging.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeMove {
    Start,
    /// The first resize step of this drag (none for a plain move).
    Sizing,
    /// Where the window ended up (physical pixels).
    End(Rect),
}

/// Memory, for picking a model that fits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Memory {
    pub total_bytes: u64,
    pub available_bytes: u64,
}

/// The startup task's id in the Store package's manifest (`windows.startupTask`).
pub const STARTUP_TASK_ID: &str = "PlainlyStartup";

/// The app's Microsoft Store licence (`store_license`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum License {
    /// Bought, or not a Store trial (the GitHub install, a test package): nothing to check.
    Full,
    /// The free trial, with whole days left (rounded up).
    Trial { days_left: u32 },
    /// The trial is over and the app isn't bought.
    TrialEnded,
}

impl License {
    /// Days left from the trial's remaining time; a part of a day counts as a day.
    pub fn trial(remaining_secs: i64) -> License {
        const DAY: i64 = 24 * 60 * 60;
        if remaining_secs <= 0 {
            return License::TrialEnded;
        }
        let days = (remaining_secs + DAY - 1) / DAY;
        License::Trial {
            days_left: u32::try_from(days).unwrap_or(u32::MAX),
        }
    }
}

#[cfg(windows)]
pub use imp::{
    ClickOutsideWatcher, DoubleCopyWatcher, capture_selection, cursor_position,
    foreground_process_name, hide_window, is_packaged, kill_with_app, memory, prepare_popup_window,
    process_memory, remove_frame, set_clipboard_text, set_popup_focus, set_startup_task,
    show_window_at, speak, started_by_startup_task, startup_task_enabled, store_license,
    watch_size_move, work_area_at,
};

#[cfg(not(windows))]
mod stub {
    use super::*;

    pub fn capture_selection(_allow_clipboard: bool) -> Result<Option<Selection>, Error> {
        Err(Error::Unsupported)
    }
    pub fn cursor_position() -> Option<(i32, i32)> {
        None
    }
    pub fn work_area_at(_x: i32, _y: i32) -> Option<Rect> {
        None
    }
    pub fn prepare_popup_window(_hwnd: isize) -> Result<(), Error> {
        Err(Error::Unsupported)
    }
    pub fn remove_frame(_hwnd: isize) -> Result<(), Error> {
        Err(Error::Unsupported)
    }
    pub fn set_popup_focus(_hwnd: isize, _focus: bool) -> Result<(), Error> {
        Err(Error::Unsupported)
    }
    pub fn show_window_at(_hwnd: isize, _x: i32, _y: i32, _w: i32, _h: i32) -> Result<(), Error> {
        Err(Error::Unsupported)
    }
    pub fn hide_window(_hwnd: isize) {}
    pub fn watch_size_move(
        _hwnd: isize,
        _min_css: (i32, i32),
        _on_change: impl Fn(SizeMove) + Send + Sync + 'static,
    ) -> Result<(), Error> {
        Err(Error::Unsupported)
    }
    pub fn place_window_async(
        _hwnd: isize,
        _x: i32,
        _y: i32,
        _w: i32,
        _h: i32,
    ) -> Result<(), Error> {
        Err(Error::Unsupported)
    }
    pub fn primary_button_down() -> bool {
        false
    }
    pub fn kill_with_app(_pid: u32) -> Result<(), Error> {
        Err(Error::Unsupported)
    }
    pub fn memory() -> Option<Memory> {
        None
    }
    /// Only Windows has MSIX packages.
    pub fn is_packaged() -> bool {
        false
    }
    pub fn started_by_startup_task() -> bool {
        false
    }
    pub fn set_startup_task(_enabled: bool) -> Result<bool, Error> {
        Err(Error::Unsupported)
    }
    pub fn startup_task_enabled() -> Result<bool, Error> {
        Err(Error::Unsupported)
    }
    pub fn store_license() -> Result<License, Error> {
        Ok(License::Full)
    }
    /// The foreground app's program file name (Windows only).
    pub fn foreground_process_name() -> Option<String> {
        None
    }
    /// Memory a process is using now (resident set, from Linux `/proc`), in bytes.
    pub fn process_memory(pid: u32) -> Option<u64> {
        let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
        let kb: u64 = status
            .lines()
            .find(|l| l.starts_with("VmRSS:"))?
            .split_whitespace()
            .nth(1)?
            .parse()
            .ok()?;
        Some(kb * 1024)
    }
    pub fn set_clipboard_text(_text: &str) -> Result<(), Error> {
        Err(Error::Unsupported)
    }
    /// Reads text aloud with the system voice (Windows only).
    pub fn speak(_text: &str) -> Result<(), Error> {
        Err(Error::Unsupported)
    }

    /// Calls back with the text when Ctrl+C is pressed twice quickly (Windows only).
    pub struct DoubleCopyWatcher;
    impl DoubleCopyWatcher {
        pub fn start(
            _on_double_copy: impl Fn(String) + Send + Sync + 'static,
        ) -> Result<Self, Error> {
            Err(Error::Unsupported)
        }
    }

    /// Calls back when the mouse is pressed outside a rectangle, and before a press
    /// inside it reaches the window (Windows only).
    pub struct ClickOutsideWatcher;
    impl ClickOutsideWatcher {
        pub fn start(
            _on_click_outside: impl Fn() + Send + Sync + 'static,
            _on_click_inside: impl Fn() + Send + Sync + 'static,
        ) -> Self {
            ClickOutsideWatcher
        }
        pub fn set_rect(&self, _rect: Option<Rect>) {}
    }
}

#[cfg(not(windows))]
pub use stub::*;

#[cfg(test)]
mod tests {
    #[test]
    #[cfg(any(windows, target_os = "linux"))]
    fn reads_this_process_memory() {
        let bytes = super::process_memory(std::process::id()).expect("own memory");
        // A test binary uses at least a megabyte and far less than a terabyte.
        assert!((1 << 20..1 << 40).contains(&bytes), "{bytes}");
    }

    #[test]
    fn startup_task_id_matches_the_store_manifest() {
        let manifest = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../src-tauri/windows/msix/AppxManifest.xml"),
        )
        .expect("the Store manifest");
        let declared = format!(r#"TaskId="{}""#, super::STARTUP_TASK_ID);
        assert!(
            manifest.contains(&declared),
            "{declared} not in the manifest"
        );
    }

    #[test]
    fn trial_days_round_up_and_end_at_zero() {
        use super::License;
        const DAY: i64 = 24 * 60 * 60;
        assert_eq!(License::trial(7 * DAY), License::Trial { days_left: 7 });
        assert_eq!(License::trial(6 * DAY + 1), License::Trial { days_left: 7 });
        assert_eq!(License::trial(1), License::Trial { days_left: 1 });
        assert_eq!(License::trial(0), License::TrialEnded);
        assert_eq!(License::trial(-5), License::TrialEnded);
    }

    #[test]
    fn unknown_process_has_no_memory() {
        assert_eq!(super::process_memory(u32::MAX - 1), None);
    }
}
