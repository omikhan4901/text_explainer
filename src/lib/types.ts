// TypeScript mirrors of the Rust types the app sends (serde field names).

export type Level = "simpler" | "plain" | "clearer";
export const LEVELS: Level[] = ["simpler", "plain", "clearer"];

export type OutputChoice = { mode: "same_as_text" } | { mode: "fixed"; code: string };

export type ModelChoice =
  | { kind: "none" }
  | { kind: "catalog"; id: string }
  | { kind: "file"; path: string }
  | { kind: "endpoint"; base_url: string; model: string; api_key?: string | null };

export type Theme = "system" | "light" | "dark";
export type AccentName = "plum" | "saffron" | "garnet" | "ink";
export type ReadingFont = "plex" | "atkinson" | "serif";

export interface Appearance {
  theme: Theme;
  accent: AccentName;
  reading_font: ReadingFont;
  font_size: number;
  line_height: number;
}

export interface CustomPrompts {
  simpler: string | null;
  plain: string | null;
  clearer: string | null;
}

/** A site the card can show in a tab; `{query}` and `{lang}` are filled in. */
export interface WebSource {
  id: string;
  name: string;
  url: string;
  enabled: boolean;
  words: boolean;
  passages: boolean;
}

export interface WebTab {
  id: string;
  name: string;
}

export type WebLanguage = { mode: "automatic" } | { mode: "same_as_translation" } | { mode: "fixed"; code: string };

export interface CardSize {
  width: number;
  height: number;
}

export interface Settings {
  version: number;
  hotkey: string;
  double_copy: boolean;
  clipboard_fallback: boolean;
  level: Level;
  output: OutputChoice;
  model: ModelChoice;
  temperature: number;
  top_p: number;
  context_size: number;
  threads: number | null;
  idle_unload_minutes: number;
  /** Free the model's memory as soon as the card closes. */
  unload_on_close: boolean;
  /** The card's size after the person resized it (CSS pixels); null fits it to its content. */
  card_size: CardSize | null;
  prompts: CustomPrompts;
  extra_server_args: string[];
  appearance: Appearance;
  start_with_windows: boolean;
  first_run_done: boolean;
  sources: WebSource[];
  offline_only: boolean;
  translate_to: string;
  /** Which language search sites show their pages in. */
  web_language: WebLanguage;
  /** Shortcut for the Look up box; "" for none. */
  lookup_hotkey: string;
  /** Program files (`keepass.exe`) where the card never reads a selection. */
  excluded_apps: string[];
  keep_history: boolean;
  history_days: number;
  check_updates: boolean;
  /** The newest What's new entry seen (an ISO date id); empty before the first. */
  whats_new_seen: string;
}

export type Tier = "fastest" | "fast" | "balanced" | "best";
export type Fit = "comfortable" | "tight" | "too_big";

export interface ModelInfo {
  id: string;
  name: string;
  maker: string;
  tier: Tier;
  params: string;
  quant: string;
  file_name: string;
  url: string;
  size_bytes: number;
  sha256: string;
  license: string;
  license_url: string;
  note: string;
  ram_needed_bytes: number;
  fit: Fit;
  installed: boolean;
  partial_bytes: number;
}

/** A GGUF model already on this computer (`discover.rs`). */
export interface FoundModel {
  name: string;
  path: string;
  size_bytes: number;
  source: string;
  ram_needed_bytes: number;
  fit: Fit;
}

export interface LanguageInfo {
  code: string;
  name: string;
  native: string;
}

export interface AppInfo {
  version: string;
  models: ModelInfo[];
  recommended: string;
  total_ram_bytes: number | null;
  languages: LanguageInfo[];
  /** The "Translate into" choices; `ai` is false for those only the web Translate tab can do. */
  translate_languages: TranslateLanguage[];
  engine_found: boolean;
  /** This build can update itself (it carries the update key). */
  updates: boolean;
  /** Installed from the Microsoft Store: the Store updates it. */
  packaged: boolean;
  license: License;
  model_loaded: boolean;
  downloading: string | null;
  paused: boolean;
  /** "starting": not registered yet, still being tried quietly (just after starting). */
  hotkey: "active" | "starting" | "taken";
  default_prompts: { simpler: string; plain: string; clearer: string };
}

/** The Store licence; always "full" for a GitHub install. */
export type License = { kind: "full" } | { kind: "trial"; days_left: number } | { kind: "trial_ended" };

export type SelectionKind = "empty" | "word" | "phrase" | "passage";

export interface Fact {
  kind: "number" | "acronym" | "name";
  text: string;
}

export interface Report {
  missing: Fact[];
  added: Fact[];
}

export interface Timings {
  prompt_n?: number | null;
  prompt_ms?: number | null;
  predicted_n?: number | null;
  predicted_ms?: number | null;
  predicted_per_second?: number | null;
}

export type ExplainEvent =
  | {
      type: "started";
      kind: SelectionKind;
      source: string;
      truncated: boolean;
      grade_before: number | null;
      parts: number;
      /** The source text of each part, in order (pairs the translation with it). */
      source_parts: string[];
      language: string | null;
    }
  | { type: "loading" }
  | { type: "delta"; part: number; text: string }
  | { type: "part_done"; part: number; text: string }
  | { type: "restart_part"; part: number }
  | {
      type: "done";
      text: string;
      grade_after: number | null;
      report: Report;
      timings: Timings | null;
      elapsed_ms: number;
    }
  | { type: "error"; message: string; detail: string | null };

export interface Sense {
  pos: "noun" | "verb" | "adjective" | "adverb";
  definition: string;
  example: string | null;
  synonyms: string[];
}

export interface DictionaryEntry {
  lemma: string;
  senses: Sense[];
}

/** Whether the model works on this request: now, once its tab is opened, or not at all
 * (no model set up; the dictionary is the whole answer). */
export type AiMode = "running" | "deferred" | "off";

export type PopupEvent =
  | { type: "open"; id: number; ai: AiMode; kind: SelectionKind; query: string; web: WebTab[]; translate: TranslateAvailability }
  | { type: "dictionary"; id: number; entry: DictionaryEntry }
  | { type: "explain"; id: number; task: AiTask; event: ExplainEvent }
  | { type: "no_selection"; hotkey: string }
  | { type: "no_model" }
  | { type: "capture_failed"; message: string }
  | { type: "settings" };

export type DownloadEvent =
  | { state: "progress"; id: string; downloaded: number; total: number; bytes_per_sec: number }
  | { state: "done"; id: string }
  | { state: "failed"; id: string; message: string }
  | { state: "cancelled"; id: string };

/** What a lookup or saved word was (the card's classification; never "empty"). */
export type WordKind = "word" | "phrase" | "passage";

/** A word in the Word book (`history.rs`). Times are unix milliseconds. */
export interface SavedWord {
  id: number;
  term: string;
  kind: WordKind;
  definition: string | null;
  explanation: string | null;
  context: string | null;
  created_at: number;
  updated_at: number;
}

/** A word to save; missing texts keep what is saved already. */
export interface NewWord {
  term: string;
  kind: WordKind;
  definition: string | null;
  explanation: string | null;
}

/** Something the card was opened on. */
export interface Lookup {
  id: number;
  query: string;
  kind: WordKind;
  created_at: number;
}

/** One page of a list, and how many there are in all. */
export interface Page<T> {
  items: T[];
  total: number;
}

export type ExportFormat = "csv" | "anki";

/** What the card's AI tab does: explain at the reading level, or translate (`translate.rs`). */
export type AiTask = "explain" | "translate";

/** Whether the AI can translate this selection into the language chosen in Settings. */
export type TranslateAvailability = (
  | { state: "available"; code: string; name: string }
  | { state: "same_language"; name: string }
  | { state: "unsupported"; name: string }
) & {
  /** The selection's own language, when it can be told. */
  source: LanguageName | null;
};

/** A language as the card names it ("bn", "Bangla"). */
export interface LanguageName {
  code: string;
  name: string;
}

export interface TranslateLanguage {
  code: string;
  name: string;
  native: string;
  ai: boolean;
  /** The language guard's code for it ("zh" for "zh-CN"), or null when only the web can. */
  lang: string | null;
}

/** What a manual update check found (when there is a new version, the app asks itself). */
export type UpdateStatus = { state: "unavailable" } | { state: "up_to_date" } | { state: "busy" } | { state: "declined"; version: string };

/** How an update the person accepted is going (`te://update`). */
export type UpdateProgress =
  | { state: "downloading"; version: string; downloaded: number; total: number | null }
  | { state: "installing"; version: string }
  | { state: "failed"; version: string; message: string };
