//! Settings, stored as JSON in the app's config folder. Unknown or missing fields fall
//! back to defaults, out-of-range values are clamped, and a file that can't be read is
//! kept aside (never silently overwritten) so nothing the person set is lost for good.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::explain::OutputChoice;
use crate::prompt::Level;
use crate::rules;
use crate::sources::{self, WebLanguage, WebSource};

pub const CURRENT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    /// Global shortcut in Tauri's format, e.g. "Ctrl+Shift+Space".
    pub hotkey: String,
    /// Pressing Ctrl+C twice explains the copied text.
    pub double_copy: bool,
    /// When an app doesn't expose its selection, the hotkey may copy it (the clipboard is
    /// restored afterwards).
    pub clipboard_fallback: bool,
    pub level: Level,
    pub output: OutputChoice,
    pub model: ModelChoice,
    pub temperature: f32,
    pub top_p: f32,
    pub context_size: u32,
    /// CPU threads for the model; `None` lets llama.cpp choose.
    pub threads: Option<u32>,
    /// Unload the model after this many idle minutes (0 = keep it loaded).
    pub idle_unload_minutes: u32,
    /// Free the model's memory as soon as the card closes (the AI tab loads it again).
    pub unload_on_close: bool,
    /// The card's size after the person resized it (CSS pixels); `None` fits it to what it
    /// shows.
    pub card_size: Option<CardSize>,
    pub prompts: CustomPrompts,
    /// Extra llama-server arguments (advanced).
    pub extra_server_args: Vec<String>,
    pub appearance: Appearance,
    pub start_with_windows: bool,
    pub first_run_done: bool,
    /// Web sources shown as tabs on the card (`sources.rs`).
    pub sources: Vec<WebSource>,
    /// Hides every web source: nothing the person reads leaves the computer. Off by
    /// default: the card opens on a web search (the owner's decision, 15 October 2026).
    pub offline_only: bool,
    /// Language code for `{lang}` in source addresses (the Translate tab's target).
    pub translate_to: String,
    /// Which language search sites show their pages in (English unless changed).
    pub web_language: WebLanguage,
    /// Shortcut that opens the Look up box, in the same format as `hotkey`; empty for none.
    pub lookup_hotkey: String,
    /// Program files (`keepass.exe`) where the card never reads a selection (`rules.rs`).
    pub excluded_apps: Vec<String>,
    /// Keep a list of what the card opened on (`history.rs`), on this computer only.
    pub keep_history: bool,
    /// Lookups older than this many days are deleted (1 to 365).
    pub history_days: u32,
    /// Look for a new version on GitHub every few hours and offer to install it.
    pub check_updates: bool,
    /// The newest "What's new" entry the person has seen (its id, an ISO date). Empty until
    /// the first one: newer entries are shown once in the main window.
    pub whats_new_seen: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            version: CURRENT_VERSION,
            hotkey: "Ctrl+Shift+Space".into(),
            double_copy: true,
            clipboard_fallback: true,
            level: Level::Plain,
            output: OutputChoice::SameAsText,
            model: ModelChoice::None,
            temperature: 0.3,
            top_p: 0.9,
            context_size: 4096,
            threads: None,
            idle_unload_minutes: 10,
            unload_on_close: true,
            card_size: None,
            prompts: CustomPrompts::default(),
            extra_server_args: Vec::new(),
            appearance: Appearance::default(),
            start_with_windows: true,
            first_run_done: false,
            sources: sources::defaults(),
            offline_only: false,
            translate_to: "en".into(),
            web_language: WebLanguage::default(),
            lookup_hotkey: String::new(),
            excluded_apps: rules::defaults(),
            keep_history: true,
            history_days: 30,
            check_updates: true,
            whats_new_seen: String::new(),
        }
    }
}

/// The card's width and height in CSS pixels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CardSize {
    pub width: f64,
    pub height: f64,
}

impl CardSize {
    pub const MIN: CardSize = CardSize {
        width: 320.0,
        height: 200.0,
    };
    pub const MAX: CardSize = CardSize {
        width: 2400.0,
        height: 1600.0,
    };

    fn sanitized(self) -> Option<CardSize> {
        (self.width.is_finite() && self.height.is_finite()).then(|| CardSize {
            width: self.width.clamp(Self::MIN.width, Self::MAX.width).round(),
            height: self
                .height
                .clamp(Self::MIN.height, Self::MAX.height)
                .round(),
        })
    }
}

/// Which model answers.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ModelChoice {
    #[default]
    None,
    /// A model from the catalog, downloaded into the app's models folder.
    Catalog { id: String },
    /// Any GGUF file the person picked.
    File { path: PathBuf },
    /// A local OpenAI-compatible server (Ollama, LM Studio, …).
    Endpoint {
        base_url: String,
        model: String,
        #[serde(default)]
        api_key: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomPrompts {
    pub simpler: Option<String>,
    pub plain: Option<String>,
    pub clearer: Option<String>,
}

impl CustomPrompts {
    pub fn for_level(&self, level: Level) -> Option<&str> {
        match level {
            Level::Simpler => self.simpler.as_deref(),
            Level::Plain => self.plain.as_deref(),
            Level::Clearer => self.clearer.as_deref(),
        }
        .filter(|p| !p.trim().is_empty())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Accent {
    /// Near-black: the calm default.
    #[default]
    Ink,
    Plum,
    Saffron,
    Garnet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadingFont {
    #[default]
    Plex,
    /// Atkinson Hyperlegible: designed for low-vision readers.
    Atkinson,
    Serif,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub theme: Theme,
    pub accent: Accent,
    pub reading_font: ReadingFont,
    /// Card text size in CSS pixels.
    pub font_size: u32,
    pub line_height: f32,
}

impl Default for Appearance {
    fn default() -> Self {
        Appearance {
            theme: Theme::System,
            accent: Accent::Ink,
            reading_font: ReadingFont::Plex,
            font_size: 15,
            line_height: 1.6,
        }
    }
}

impl Settings {
    /// Brings every value into its allowed range.
    pub fn sanitized(mut self) -> Self {
        self.version = CURRENT_VERSION;
        self.temperature = finite_or(self.temperature, 0.3).clamp(0.0, 2.0);
        self.top_p = finite_or(self.top_p, 0.9).clamp(0.05, 1.0);
        self.context_size = self.context_size.clamp(1024, 32_768);
        self.threads = self.threads.map(|t| t.clamp(1, 64));
        self.idle_unload_minutes = self.idle_unload_minutes.min(24 * 60);
        self.card_size = self.card_size.and_then(CardSize::sanitized);
        self.appearance.font_size = self.appearance.font_size.clamp(12, 24);
        self.appearance.line_height = finite_or(self.appearance.line_height, 1.6).clamp(1.2, 2.2);
        if self.hotkey.trim().is_empty() {
            self.hotkey = Settings::default().hotkey;
        }
        self.extra_server_args.retain(|a| !a.trim().is_empty());
        sources::sanitize(&mut self.sources);
        self.web_language = self.web_language.sanitized();
        let lang = self.translate_to.trim();
        self.translate_to = if !lang.is_empty()
            && lang.len() <= 12
            && lang.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            lang.to_string()
        } else {
            "en".into()
        };
        self.lookup_hotkey = self.lookup_hotkey.trim().to_string();
        if self.lookup_hotkey.eq_ignore_ascii_case(&self.hotkey) {
            self.lookup_hotkey.clear();
        }
        self.excluded_apps = rules::sanitize(std::mem::take(&mut self.excluded_apps));
        self.history_days = self.history_days.clamp(1, 365);
        // An entry id is a date like "2026-12-03" (a letter after it for a second one that
        // day); anything else would compare oddly, so it's dropped and the newest shows again.
        let seen = self.whats_new_seen.trim();
        self.whats_new_seen = if seen.len() <= 16
            && seen
                .chars()
                .all(|c| c.is_ascii_digit() || c.is_ascii_lowercase() || c == '-')
        {
            seen.to_string()
        } else {
            String::new()
        };
        self
    }

    /// Loads settings. A missing file gives defaults; an unreadable one is renamed to
    /// `settings.broken.json` (so it can be recovered) and defaults are used.
    pub fn load(path: &Path) -> Settings {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Settings::default();
        };
        match serde_json::from_str::<Settings>(&text) {
            Ok(s) => s.sanitized(),
            Err(e) => {
                tracing::warn!(
                    "settings file unreadable ({e}); keeping it aside and using defaults"
                );
                let _ = std::fs::rename(path, path.with_file_name("settings.broken.json"));
                Settings::default()
            }
        }
    }

    /// Saves atomically: a crash mid-write never leaves a half-written file.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(
            &tmp,
            serde_json::to_vec_pretty(self).expect("settings serialise"),
        )?;
        std::fs::rename(&tmp, path)
    }
}

fn finite_or(v: f32, fallback: f32) -> f32 {
    if v.is_finite() { v } else { fallback }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let s = Settings {
            level: Level::Simpler,
            model: ModelChoice::Endpoint {
                base_url: "http://127.0.0.1:11434/v1".into(),
                model: "qwen3.5:4b".into(),
                api_key: None,
            },
            output: OutputChoice::Fixed("bn".into()),
            ..Default::default()
        };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path), s);
        assert!(!path.with_extension("json.tmp").exists());
    }

    #[test]
    fn missing_file_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            Settings::load(&dir.path().join("nope.json")),
            Settings::default()
        );
    }

    #[test]
    fn partial_files_keep_what_they_have() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(
            &path,
            r#"{"level":"clearer","appearance":{"font_size":18}}"#,
        )
        .unwrap();
        let s = Settings::load(&path);
        assert_eq!(s.level, Level::Clearer);
        assert_eq!(s.appearance.font_size, 18);
        assert_eq!(s.appearance.line_height, 1.6);
        assert_eq!(s.hotkey, "Ctrl+Shift+Space");
    }

    #[test]
    fn card_size_is_kept_in_range() {
        let sized = |width, height| {
            Settings {
                card_size: Some(CardSize { width, height }),
                ..Default::default()
            }
            .sanitized()
            .card_size
        };
        assert_eq!(
            sized(10.0, 99_999.0),
            Some(CardSize {
                width: 320.0,
                height: 1600.0
            })
        );
        assert_eq!(
            sized(520.4, 610.6),
            Some(CardSize {
                width: 520.0,
                height: 611.0
            })
        );
        assert_eq!(sized(f64::NAN, 400.0), None);
        assert_eq!(sized(500.0, f64::INFINITY), None);
    }

    #[test]
    fn older_files_free_the_model_when_the_card_closes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"idle_unload_minutes":30}"#).unwrap();
        let s = Settings::load(&path);
        assert!(s.unload_on_close);
        assert_eq!(s.idle_unload_minutes, 30);
        assert_eq!(s.web_language, sources::WebLanguage::Fixed("en".into()));
        assert_eq!(s.card_size, None);
    }

    #[test]
    fn broken_files_are_kept_aside() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
        assert!(dir.path().join("settings.broken.json").exists());
        assert!(!path.exists());
    }

    #[test]
    fn values_are_clamped() {
        let s = Settings {
            temperature: f32::NAN,
            top_p: 7.0,
            context_size: 10,
            threads: Some(0),
            hotkey: "  ".into(),
            appearance: Appearance {
                font_size: 99,
                line_height: 0.5,
                ..Default::default()
            },
            extra_server_args: vec!["".into(), "--mlock".into()],
            ..Default::default()
        }
        .sanitized();
        assert_eq!(s.temperature, 0.3);
        assert_eq!(s.top_p, 1.0);
        assert_eq!(s.context_size, 1024);
        assert_eq!(s.threads, Some(1));
        assert_eq!(s.hotkey, "Ctrl+Shift+Space");
        assert_eq!(s.appearance.font_size, 24);
        assert_eq!(s.appearance.line_height, 1.2);
        assert_eq!(s.extra_server_args, vec!["--mlock".to_string()]);
    }

    #[test]
    fn web_sources_default_on_and_survive_bad_files() {
        let s = Settings::default();
        assert!(
            !s.offline_only,
            "the card searches the web first by default"
        );
        assert!(s.sources.iter().any(|w| w.id == "wikipedia"));

        // Older settings files have no sources: they get the built-in list.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"level":"plain"}"#).unwrap();
        let loaded = Settings::load(&path);
        assert_eq!(loaded.sources, sources::defaults());
        assert!(!loaded.offline_only);

        let odd = Settings {
            translate_to: "en&x=<script>".into(),
            sources: vec![WebSource {
                id: "evil".into(),
                name: "Evil".into(),
                url: "javascript:alert({query})".into(),
                enabled: true,
                words: true,
                passages: true,
            }],
            ..Default::default()
        }
        .sanitized();
        assert_eq!(odd.translate_to, "en");
        assert!(!odd.sources[0].enabled);
        assert_eq!(
            Settings {
                translate_to: " zh-Hans ".into(),
                ..Default::default()
            }
            .sanitized()
            .translate_to,
            "zh-Hans"
        );
    }

    #[test]
    fn look_up_shortcut_is_off_by_default_and_never_the_main_one() {
        assert_eq!(Settings::default().lookup_hotkey, "");
        let s = Settings {
            lookup_hotkey: "  Ctrl+Alt+L ".into(),
            ..Default::default()
        }
        .sanitized();
        assert_eq!(s.lookup_hotkey, "Ctrl+Alt+L");
        let same = Settings {
            lookup_hotkey: "ctrl+shift+space".into(),
            ..Default::default()
        }
        .sanitized();
        assert_eq!(same.lookup_hotkey, "");
    }

    #[test]
    fn excluded_apps_default_to_password_managers_and_are_cleaned() {
        assert!(
            Settings::default()
                .excluded_apps
                .contains(&"keepass.exe".to_string())
        );

        // Older settings files have no list: they get the password managers.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"level":"plain"}"#).unwrap();
        let loaded = Settings::load(&path);
        assert_eq!(loaded.excluded_apps, rules::defaults());
        assert_eq!(loaded.lookup_hotkey, "");

        // A junk list is cleaned.
        std::fs::write(
            &path,
            r#"{"excluded_apps":["Notes.EXE","notes.exe","","calc","C:\\Apps\\Tool.exe"]}"#,
        )
        .unwrap();
        assert_eq!(
            Settings::load(&path).excluded_apps,
            vec!["notes.exe", "tool.exe"]
        );

        // An empty list stays empty: the person removed them all.
        std::fs::write(&path, r#"{"excluded_apps":[]}"#).unwrap();
        assert!(Settings::load(&path).excluded_apps.is_empty());
    }

    #[test]
    fn history_settings_default_and_clamp() {
        // Settings files from before the word book have neither field.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"level":"plain","offline_only":true}"#).unwrap();
        let loaded = Settings::load(&path);
        assert!(loaded.keep_history);
        assert_eq!(loaded.history_days, 30);
        assert!(loaded.offline_only);

        std::fs::write(&path, r#"{"keep_history":false,"history_days":0}"#).unwrap();
        let loaded = Settings::load(&path);
        assert!(!loaded.keep_history);
        assert_eq!(loaded.history_days, 1);
        let long = Settings {
            history_days: 10_000,
            ..Default::default()
        }
        .sanitized();
        assert_eq!(long.history_days, 365);
    }

    #[test]
    fn whats_new_seen_defaults_empty_and_keeps_only_entry_ids() {
        assert_eq!(Settings::default().whats_new_seen, "");
        let keep = |id: &str| {
            Settings {
                whats_new_seen: id.into(),
                ..Default::default()
            }
            .sanitized()
            .whats_new_seen
        };
        assert_eq!(keep("2026-12-03"), "2026-12-03");
        assert_eq!(keep(" 2026-12-03b "), "2026-12-03b");
        assert_eq!(keep("<script>"), "");
        assert_eq!(keep("2026-12-03-and-a-lot-more"), "");
        // Files from before this setting load with it empty.
        let old: Settings = serde_json::from_str(r#"{"check_updates":false}"#).unwrap();
        assert_eq!(old.whats_new_seen, "");
    }

    #[test]
    fn empty_custom_prompts_are_ignored() {
        let p = CustomPrompts {
            plain: Some("  ".into()),
            simpler: Some("Be simple.".into()),
            clearer: None,
        };
        assert_eq!(p.for_level(Level::Plain), None);
        assert_eq!(p.for_level(Level::Simpler), Some("Be simple."));
    }
}
