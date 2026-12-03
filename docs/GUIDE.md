# How Plainly works

A guide to the code for anyone changing it. Keep it true when you change how things work.

## The pieces

| Folder | What it is | Runs on |
|---|---|---|
| `crates/core` (`te-core`) | All logic: text repair, language and meaning guards, prompts, the model engine, dictionary, downloads, settings, the Word book and history | Anywhere (tested on Linux and Windows) |
| `crates/win` (`te-win`) | Windows integration: reading the selection, the clipboard, the popup window, mouse hook, job object, Listen (SAPI voice) | Windows (stubs elsewhere) |
| `crates/eval` (`te-eval`) | The model evaluation (see `docs/models.md`) | Linux CI |
| `src-tauri` | The app: tray, hotkey, popup placement, commands | Windows |
| `src` | The interface: `popup/` (reading card) and `main/` (settings, first run) | WebView2 |

## One request, step by step

1. **Trigger** (`src-tauri/src/trigger.rs`). The hotkey runs `te_win::capture_selection`
   on a background thread: UI Automation first (`crates/win/src/imp/uia.rs`, 450 ms
   limit), then, if allowed, the clipboard fallback (`clipboard.rs`: snapshot every
   format, release the hotkey's modifiers, send Ctrl+C, wait for the clipboard sequence
   number to change, read, restore). Double Ctrl+C comes from a clipboard listener in the
   same file and hands over the copied text directly.
2. **Card opens** (`src-tauri/src/popup.rs`). Placed by the selection's screen rectangle
   (or the mouse), on the right monitor, on the side with room (`crates/win/src/placement.rs`),
   shown with `SWP_NOACTIVATE` so the reading app keeps focus: opening a card never takes
   it. It stays open until its X is pressed (the owner's call, 15 October 2026: it closed
   too easily). Esc closes it too: a global shortcut while the person is still in the
   other app, released when they click in another app (a low-level mouse hook sees every
   press). A press inside the card is seen by the same hook before the card gets it, and
   makes the card activatable in time for that press to activate it (`popup::focus_card`,
   the owner's decision, 15 October 2026: "whenever I click within the app, make it
   active"). From then on it behaves like any window: its fields and the web page take
   typing, Esc is handled by the page, and pressing its header or bottom right corner
   (`popup_drag`) hands over to Windows' own moving and resizing (the window is
   resizable, so its edges resize too). A subclass of the window
   (`te_win::watch_size_move`) hears when that starts, the first resize step (the card
   then fills its window) and where the window ended up: a moved card stays where it was
   put, a resized card's size is saved (`settings.card_size`, at least 320 by 200). Two
   attempts that drove the drag from the page failed on a real PC: the page's mouse
   coordinates go stale while its window moves, and Windows reports the button as not
   held while another app is in front. The card opens at the size the page last reported
   (`AppState::card_size`): the page reports only changes, so starting from a fixed
   height left a card that kept its size cut off. Double-click the corner to fit it to
   its content again.
3. **Tabs** (`trigger.rs`, `crates/core/src/sources.rs`). The `open` event lists the
   card's web tabs (`sources::tabs_for`: enabled sources for words or for passages, none
   while Offline only is on) and the selection's kind. For one word or a short term the
   WordNet entry (`crates/core/src/dictionary.rs`) follows at once. The model doesn't
   start (`ai: "deferred"`) unless there is nothing else to show (`"running"`); with no
   model it's `"off"`. Opening "Explain with AI" makes the card call `explain_now`, which
   runs step 4 for that request if it's still the current one; a new reading level calls
   `explain_again` (same request, the card stays on its tab).
4. **Web tabs** (`popup.rs`). The card measures its content area and calls `web_show`
   (async: creating a web view from a sync command can deadlock on Windows), which builds
   the page address from the source's template (`sources::build_url`: the selection is
   percent-encoded and can't change the host) and shows one child web view (`popup-web`,
   Tauri's `unstable` multi-webview) over that area: incognito, never focused on its own,
   http(s) navigation only, new windows sent to the default browser. It asks for phone
   pages (a mobile user agent), which fit a card; desktop pages scrolled sideways. Google
   and Bing are asked for their page in the "Web pages in" language (Sources page,
   `settings.web_language`: English unless changed, the owner's choice; Automatic lets
   the site guess from where the person is). `sources::with_page_language` adds Google's
   `hl` or Bing's `setlang`, never over a language the address already names. The
   card sends the area again when it changes size. Clicking into the page activates the
   card like any other click in it (step 2), so the person can type there. It gets no app
   permissions (it's remote content). Other tabs call `web_hide`; closing the card closes
   the web view to free its memory. The main window's Sources page edits the list
   (`settings.sources`, `offline_only`, `translate_to`).
5. **Pipeline** (`crates/core/src/explain.rs`): repair the text (`text.rs`), classify it,
   detect its language (`language.rs`), decide the allowed scripts and build the GBNF
   grammar, split long text into parts, then for each part: build the prompt
   (`prompt.rs`), stream from llama-server (`engine/`), clean the stream (`output.rs`),
   check the script; on drift, retry once with a stricter instruction. Finally the
   meaning check (`meaning.rs`) and reading grade (`readability.rs`, English only).
6. **Card updates** (`src/popup/state.ts` reduces the events and the tab choice;
   `Popup.tsx` renders them). Tabs (`tabs()` in `state.ts`): web searches, then the
   dictionary for words, then "Explain with AI", pinned at the right of the tab row. With
   web tabs every tab keeps the page's height so switching doesn't resize the card;
   otherwise the window is resized to the card as text streams in. Once the person sizes
   the card, every tab fills it instead. The level switch and
   grade sit in the AI tab's footer on passages.

## The Look up box

`src-tauri/src/lookup.rs` and `src/lookup/` (`lookup.html`). A small frameless window
(label `lookup`) to type a word or phrase, opened three ways: "Look up…" at the top of the
tray menu, the main shortcut when nothing is selected (`trigger::on_hotkey`, the
`Ok(None)` branch; the old "Nothing selected" card is only the fallback if the window is
missing), and its own optional shortcut (`settings.lookup_hotkey`, empty for none,
registered by `hotkey::apply_lookup`, never the same keys as the main shortcut; pressed
again it hides the box). It opens centred in the upper third of the monitor with the mouse
(`te_win::place_lookup`) and closes any open card first, which also frees Esc.

Unlike the card, the box **takes focus**: it has a text field. Esc (handled in the page)
or losing focus (`WindowEvent::Focused(false)` in `lib.rs`) hides it. So does any request to
close it (Alt+F4): `lib.rs` turns `CloseRequested` on every window into hiding, because the
card and the box are made once at start and a destroyed one would never open again. Tauri
keeps the caption style on a window without decorations and hides it only when the window
is resizable, so the fixed-size box showed Windows' own title bar: `lookup::prepare` calls
`te_win::remove_frame` at start, which takes the style off, keeps it off, and stops Windows
painting an old-style title strip on the box's transparent edge when it becomes active. Enter calls
`look_up`: the text is collapsed and capped like any query (`sources::query_text`,
`MAX_QUERY_CHARS`), empty text is refused, the box hides, and `trigger::start` opens the
card with the box's top edge as its anchor, so the card appears where the box was. The
card still never takes focus, and since nothing is clicked the click-outside hook doesn't
close it. While paused, the box's shortcut is off like every shortcut, but "Look up…" in
the tray still works: it's an explicit request. The window's capability
(`capabilities/lookup.json`) only allows listening for events.

## App rules

"Don't open in these apps" (Shortcuts page). `crates/core/src/rules.rs` keeps the list:
program file names, lowercase, without folders, ending in `.exe`, at most 64 characters,
each once, at most 50 (`settings.excluded_apps`, default: KeePass, KeePassXC, 1Password,
Bitwarden). Before the shortcut or a double Ctrl+C does anything, `trigger.rs` asks
`te_win::foreground_process_name` (the foreground window's process, opened with
`PROCESS_QUERY_LIMITED_INFORMATION`) and does nothing at all for an app on the list: no
capture, no clipboard, no card. It also remembers that app (not Plainly itself) so
Settings can offer "Add <app>" (`last_app`); names typed in Settings are checked by
`validate_app`. The Look up box doesn't read from any app, so it isn't affected.

## The interface

Design tokens are in `src/styles/tokens.css`: neutral surfaces, near-black controls
(`--control`) and one accent (`--accent`, from Settings: Ink by default, or Plum, Saffron,
Garnet) that marks only where you are (open tab, links, switches, focus). Type is Geist
(UI and the default reading font) with Geist Mono for small figures; the reading font can
be Atkinson Hyperlegible or Source Serif. Icons are Phosphor. Shared pieces are in
`src/components/ui/` (`Section` and `Group` for settings pages, `Field` and `Switch` rows,
`Segmented`, `Kbd`, `Button`). Every pair of colours meets WCAG 2.2 AA in light and dark,
checked by `e2e/a11y.spec.ts`.

## The Word book, history and Listen

- **Saving** (`src/popup/Popup.tsx`, `WordActions`). The card's header has Save (a
  bookmark, `aria-pressed`) for any selection whose header isn't cut short (the header
  holds 120 characters, the book takes terms up to 200), and Listen for words and short
  terms. On open the card asks `is_saved`. Saving stores the term (a word without its
  punctuation, `bareTerm`), its kind, the first dictionary sense and the AI answer if it
  has finished; the app adds the paragraph around the selection as context when UI
  Automation reported one. If the AI answer finishes after saving, the card saves again
  and the answer becomes the explanation. Pressing Save again removes the word.
- **History** (`trigger.rs` calls `words::record` as the card opens on a selection). Only
  when `keep_history` is on (default); the query is kept as one line of at most 300
  characters. Each insert prunes lookups older than `history_days` (1 to 365, default 30)
  and keeps the newest 2,000.
- **Storage** (`crates/core/src/history.rs`): `history.sqlite`, WAL journal,
  `foreign_keys` on, a 5 second busy timeout. The schema version is `PRAGMA user_version`
  and `migrate` brings it up step by step, each step in one transaction (running it again
  changes nothing). Tables are `STRICT` with `CHECK`s for the kinds and lengths:
  `lookups (id, query, kind, created_at)` indexed on `created_at`, and
  `saved (id, term, term_key UNIQUE, kind, definition, explanation, context, created_at,
  updated_at)`. `term_key` is the term trimmed, lowercased and with whitespace collapsed,
  so "Ubiquitous" and " ubiquitous" are one entry (no Unicode normalisation: composed and
  decomposed accents are different keys). Saving is an upsert on `term_key` that keeps
  `created_at` and replaces only the texts it is given. Search is a bound `LIKE` with
  `%`, `_` and `\` escaped. Limits are applied once, at the boundary: terms up to 200
  characters (longer is refused), definition, explanation and context cut to 8,000.
  A file that isn't a database or fails `quick_check` is renamed to
  `history.broken.sqlite` and a new one starts; a newer schema or an unwritable folder
  leaves the file alone and the book lives in memory for that run. Times are unix
  milliseconds.
- **Commands** (`src-tauri/src/words.rs`): `save_word`, `remove_word`, `is_saved`,
  `list_words` (search, pages of at most 200), `list_history`, `clear_history`,
  `export_words`, `speak`. Each runs on a blocking thread with the book's mutex held only
  inside it.
- **Words page** (`src/main/pages/Words.tsx`): Saved (search, Listen, Remove, export) and
  History (Keep history, how long, the list, Clear history after a confirm; turning
  history off offers to clear what is kept). Lists reload when the window is focused.
- **Export** (`ExportFormat` in `history.rs`). The save dialog picks the file
  (`dialog:allow-save`); the app writes it next to the target and renames it into place.
  CSV is RFC 4180 (every field quoted, CRLF), starts with a UTF-8 byte order mark so
  Excel reads Bangla, and prefixes cells starting with `=`, `+`, `-`, `@`, tab or CR with
  `'` so a spreadsheet never runs them. The Anki file is tab-separated with
  `#separator:tab` and `#html:true` headers: front is the term, back is the definition and
  explanation, HTML-escaped with line breaks as `<br>`.
- **Listen** (`crates/win/src/imp/speech.rs`): one worker thread owns a SAPI `SpVoice`
  (COM initialised on that thread) and speaks each text with `SPF_ASYNC |
  SPF_PURGEBEFORESPEAK | SPF_IS_NOT_XML`, so a new word interrupts the last and text is
  never read as SAPI markup. Windows' own voices, offline; at most 200 characters.

## Shortcuts

`src-tauri/src/hotkey.rs` registers the main shortcut and the Look up box's own. A
shortcut that can't be registered is tried again every 5 seconds (`spawn_shortcut_retry`
in `lib.rs`): right after an update or a restart, the copy of the app that is closing can
still hold it for a moment. Home says when another app uses it. No lock is held while
registering (it waits for the main thread, which takes the same lock when a shortcut is
pressed).

## The model engine

`crates/core/src/engine/server.rs` starts the bundled `llama-server.exe` on 127.0.0.1
with a random port and a random API key, from its own folder (for its DLLs), with no
console window, and logs to `%LOCALAPPDATA%\dev.omikhan.textexplainer\logs`. A Windows job
object (`te_win::kill_with_app`) ensures it dies with the app. It's started on the first
request, restarted if it crashes, and stopped when the card closes (`unload_on_close`,
on by default: the owner saw it hold memory after the card was gone) or, if the person
chose to keep it, after the idle time in Settings ("Free memory after").

## Private translation

The AI tab has two tasks: **Explain** (the plain-language rewrite at the reading level) and
**Translate to <language>**, where the language is "Translate into" on the Sources page
(the same setting the web Translate tab uses for `{lang}`). Translation runs on the local
model like an explanation, so the text never leaves the computer.

- The card opens on Explain; switching runs the same request again with the other task
  (`set_ai_task`), and events for the task just left are dropped by the card.
- Translate is offered only when it can be guarded: the target needs a script the language
  guard knows (`translate::target`; Thai, for example, is web only), and a selection
  already in that language says "Already in English" instead. A word's language is told
  from its sentence when the word alone can't tell (`translate::availability`).
- Prompts (`prompt::translate`, `prompt::translate_word`): translate everything, in order,
  keep every number, date and name, add nothing, write only the target language. A word
  gets its translation plus a short note on the sense it has in its sentence.
- The language guard constrains the answer to the target's script (plus digits,
  punctuation, and Latin for names), and the script check retries a drifted answer, as
  for explanations.
- The meaning guard compares numbers after turning native digits (Bangla, Devanagari,
  Arabic-Indic, full-width) into ASCII ones, and dates likewise. Names are not compared:
  a translation rightly writes them the target's way ("Geneva" becomes "Ginebra").
- Token budgets are per target script (`prompt::max_tokens_for_translation`): Bangla,
  Hindi, Arabic and CJK take many more tokens per word than English.
- For passages the AI tab shows two panels, stacked to fit the card: **what you selected**
  in full (labelled with its detected language, folded to four lines with "Show all"),
  then the answer ("Plain English", or the language it was translated into). The core
  sends each part's source with the `started` event; for translations,
  `src/popup/pairs.ts` pairs sentences within each part when both sides have as many
  (Unicode sentence rules, so "।" and "。" count), and pointing at a sentence in either
  panel marks its partner in the other. Explanations are paired part by part (a rewrite
  may split or merge sentences). The model's prompt is unchanged.
- The language over a translation is a button: it opens a searchable list of languages
  (type to filter, arrows and Enter to pick, Esc to close). Web-only languages and the
  text's own language can't be picked. A pick is for that card only (sent with
  `set_ai_task`); the main translation language (`translate_to`, on the Sources page)
  stays as set. Opening the list was a click in the card, so the card has the keyboard;
  the field keeps Esc for itself (it closes the list, not the card).
- Which language by default (`translate::offer`): the setting's, unless the text is
  already in it; then English, as Google Translate does (Bangla text with "Translate
  into" Bangla goes into English).
- The web translators work alongside it: the Translate tab (Google Translate) is on by
  default and Bing Translator can be turned on in Sources (it names Chinese "zh-Hans", so
  `sources::build_url` maps the setting's "zh-CN" for it). After an AI translation the
  card offers "Compare in the Translate tab"; when the AI can't translate into a language
  (web only), or no model is set up, it offers that tab instead.
- Built-in sources added in a later version join a saved list at its end, as they ship
  (`sources::sanitize`), since built-in sources can't be removed.
- Quality per model and language is measured with the eval harness's translate task
  (`docs/models.md`).

## Models already on the computer

`crates/core/src/discover.rs` looks for GGUF files the person already has: LM Studio
(`~/.lmstudio/models`, `~/.cache/lm-studio/models`), Jan, GPT4All, the Hugging Face cache,
Downloads (top level), and Ollama (its manifests name each model; the model layer is a
GGUF blob, checked to be a 64-hex-digit digest inside `blobs`). Files must start with the
GGUF magic bytes and be at least 50 MB; vision projectors and later parts of split models
are skipped, and the walk is bounded in depth and entries. Each result gets the same
memory fit as the catalog (size plus half). The Model page and first run list them
(`find_models`); "Use" sets a `file` model.

## Data on disk

- Settings: `%APPDATA%\dev.omikhan.textexplainer\settings.json` (saved atomically; an
  unreadable file is kept as `settings.broken.json`).
- Models: `models` in the install folder, so they go on the drive the person installed to
  (`%LOCALAPPDATA%\Plainly\models` by default; the owner's call, 16 October 2026). If the
  app can't write there, and in development builds, `%LOCALAPPDATA%\dev.omikhan.textexplainer\models`,
  where they were before: still read, and moved from at start when that's instant (same
  drive). Downloads resume from `.part` files and are checked against SHA-256 before use.
  Uninstalling keeps them unless "Delete the application data" is ticked; otherwise it
  says how many GB stay and offers to delete them (`installer-hooks.nsh`).
- Logs: `%LOCALAPPDATA%\dev.omikhan.textexplainer\logs` (`app.log`, `llama-server.log`).
- Word book and history: `%LOCALAPPDATA%\dev.omikhan.textexplainer\history.sqlite`
  (an unusable file is kept as `history.broken.sqlite`).

## Updating pinned things

- **llama.cpp**: run the probe workflow, update `VERSION` and the hashes in
  `scripts/fetch-llama.py`, then run the evaluation workflow before releasing.
- **Models**: the probe lists file sizes and SHA-256; update `crates/core/src/models.rs`.
- **Dictionary**: `npm` dev dependencies `wordnet-db` and `wink-lexicon`;
  `scripts/build-dictionary.py` rebuilds it.

## Installing

The NSIS installer installs for the current user (no admin prompt) as `Plainly.exe`
(`mainBinaryName`; until 16 October 2026 it was `text-explainer.exe`, the code package's
name, which confused the owner on a fresh PC). Updating from an older install, a hook
(`src-tauri/windows/installer-hooks.nsh`) closes a copy still running under the old name,
the installer deletes the old file, and the app rewrites its start-with-Windows entry on
every start so it points at the current file.

The windows are drawn by Microsoft Edge WebView2. An old one (a PC behind on Windows
Update) made the app look half broken on the owner's laptop, so: the installer updates
WebView2 when it's older than `minimumWebview2Version` (installs it when missing), and the
app checks again when it starts (`te_core::webview`, the same minimum). If it's still too
old or missing, it shows one message ("Plainly needs a Windows update", with a button to
Windows Update) and quits instead of opening half working.

## Updates

Every push to `main` builds version `0.1.<run number>` (`installer.yml`). When the
repository holds the update key, the installer is signed (minisign, Tauri's updater) and
`latest.json` is published beside it on the `latest-build` release. Installed apps read it
10 seconds after starting and then every hour (`src-tauri/src/updater.rs`, when "Check
for updates" is on), and on "Check now" (About). Offline, a check fails quietly (logged;
the next one is an hour later) and gives up after 30 seconds without an answer; "Check
now" says it couldn't check. A newer version opens the main window
with a native dialog over it (with only the tray icon showing, a dialog of its own could
open behind the app the person is in):
"Install and restart" opens the main window over a progress screen (`te://update`:
downloading with the size, then installing), downloads it, **checks the signature against
the public key built into the app**, runs the installer (passive: progress only, no questions) and opens the new
version; "Later" puts that version off until "Check now" or a newer one. A build without the key (local builds, or before
the key is set) never checks.

Setting up the key, once (it stays on the owner's PC and in GitHub's secrets):

1. On a PC with Node: `npx @tauri-apps/cli@2 signer generate -w "$env:USERPROFILE\.tauri\text-explainer.key"`
   in PowerShell, with a password. It writes `text-explainer.key` (private) and
   `text-explainer.key.pub` (public).
2. GitHub → the repository → Settings → Secrets and variables → Actions:
   Secrets → New repository secret `TAURI_SIGNING_PRIVATE_KEY` (the whole private key
   file) and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`; Variables → New repository variable
   `TAURI_UPDATER_PUBKEY` (the whole `.pub` file).
3. Install the next build by hand once. From then on it updates itself.

Losing the private key means installed apps can't take updates any more (they need one
manual install of a build with a new key). Never commit it.

### The Microsoft Store version

The same app, packaged as an MSIX by the manual "Store package (MSIX)" workflow
(`docs/STORE_PLAN.md`). `store.rs` checks once whether it runs from a package
(`te_win::is_packaged`) and changes only what has to change. There's no update key, so the
built-in updater is off and the Store updates it; About says so. Start with Windows uses
the package's startup task, which starts off and is turned on only from the switch;
Windows may refuse (the person turned it off in Task Manager or Settings, Apps, Startup),
and then the switch stays off with that message. The 7-day free trial is read from the
Store licence at start and every hour (`te_win::store_license`; Windows answers from its
own cache, the app makes no request). A test package or a bought one is `Full`. When the
trial has ended the main window shows only "Your free week is over" with the Store page and
"I've bought it" (reads the licence again), and the shortcuts open that window instead of
the card. Data lives in the package's own folder, so a Store install starts fresh and its
data goes when it is uninstalled. In the mock, `?store=trial` or `?store=ended`.

### What's new

Every push is a new version, but most change nothing people would notice, so news is
written by hand: `strings.whatsNew.entries` in `src/i18n/en.ts`, newest first. An entry's id
is the date it ships (`2026-12-03`, or `2026-12-03b` for a second one that day); ids sort as
text, and a test checks the order and the format. The setting `whats_new_seen` holds the
newest id the person has read. When the main window shows an entry newer than that (at most
three), it opens "What's new" over the page; closing it saves the newest id, so it shows
once (`src/main/whats-new.ts`, `WhatsNew.tsx`). Unseen news also brings the main window up
(`open_main`): the updater restarts the app with the arguments it started with, so an app
started at login (`--autostart`) would otherwise come back hidden and the news would wait.
Finishing first run marks everything read: a new install has nothing to catch up
on. The About page opens the full list again. In the mock, `index.html?state=ready&whatsnew=1`
shows it as after an update.

## Developing without Windows

`npx vite` serves the interface in a browser against a mock (`src/lib/mock.ts`):
`popup.html?demo=passage|word|word_offline|check|no_model|loading|error`, plus
`&tab=explain` (or `dictionary`, `web:bing`) to open a tab and `&offline=1` for Offline
only; a web tab shows its loading placeholder there (the page itself needs the app). And
`index.html?state=ready&page=model` (or `page=words`, `&tab=history`), and `lookup.html`
(the mock records every command in `window.__teMockCalls`, which the Playwright journeys
read, and keeps a small Word book in memory: `WordBook` in `src/lib/words.ts`, the same
rules as `history.rs`). `scripts/wincheck.sh clippy -p text-explainer`
type-checks the Windows app from Linux.
