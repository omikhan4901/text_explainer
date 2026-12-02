# Microsoft Store plan

Written 3 December 2026, at the owner's request. Status: step 1 (the spike) done and green;
step 0 is with the owner; step 2 is next.

## Why

The GitHub installer is unsigned, so Windows SmartScreen warns ("Windows protected your
PC") and a certificate costs about $150 to $300 a year (`PROGRESS.md`, "Decisions that
belong to the owner"). The Microsoft Store is now free to join for individual developers,
and it signs **MSIX** packages itself. A Store install has no SmartScreen warning and costs
nothing.

The catch: only MSIX gets free signing. If we submitted the current NSIS `.exe` (or an
`.msi`), we would have to sign it with a paid certificate first. So the Store needs a
second package format, built next to the NSIS installer, not instead of it.

## Decisions

- **Two channels.** The GitHub download (NSIS, self-updating, unsigned) stays for people
  who don't use the Store. The Store gets an MSIX that the Store signs and updates.
- **Build the MSIX with `makeappx`** from the Windows SDK, using a manifest kept in the
  repo (`src-tauri/windows/msix/AppxManifest.xml`). Tauri can't make MSIX itself.
  Microsoft's `winapp` CLI is the other choice, but its Tauri guide only covers local
  builds and packs only the `.exe`. `makeappx` has fewer moving parts. The spike (step 1)
  confirms the Windows SDK and `makeappx` are on GitHub's `windows-latest` runners; if they
  aren't, use `winapp`. (They are: SDK 10.0.26100 on `windows-latest`, found by the spike.)
- **Same app, one switch.** One code base. The app checks at runtime whether it runs from a
  package (`GetCurrentPackageFullName`) and changes only what has to change (below). No
  separate feature build.
- **The Store build has no update key**, so the updater is already off by the existing code
  path (`updater::available`). The Store updates the app.
- **Costs: none.** Free registration, free Store signing, standard GitHub runners. Selling
  through the Store's own payments costs 15% of each sale; that choice belongs to the owner
  (below).

## What changes when Plainly runs as an MSIX

| Area | Today (NSIS) | In the Store package | Work |
|---|---|---|---|
| Signing | Unsigned, SmartScreen warns | Signed by the Store | None |
| Updates | Own updater, `latest.json` | The Store | None: build without the update key. Check the About page hides "Check for updates" when updates are off. |
| Models | `models\` next to the app, else the data folder | The install folder is read-only, so `models_dir` already falls back to the data folder | Test only |
| Settings, word book, logs | `%LOCALAPPDATA%\dev.omikhan.textexplainer` | Windows redirects these writes into the package's own folder: the spike's log landed in `%LOCALAPPDATA%\Packages\<family>\LocalCache\Local\dev.omikhan.textexplainer\logs`. So a Store install starts fresh (no settings, models or word book from a GitHub install) and its data goes when it is uninstalled. | None for the app; FAQ line |
| Start with Windows | `tauri-plugin-autostart` writes a Run key | A packaged app's Run key is ignored. It needs a `windows.startupTask` entry in the manifest, turned on and off with the `StartupTask` API. | Code: packaged branch in the autostart setting |
| Uninstall | Hook asks about the GBs of models | No hooks. Windows deletes the package's data, so models **and the word book** go with it. | Owner's call (below); FAQ line |
| WebView2 | Installer runs the bootstrapper if needed | An MSIX can't. Windows 11 has it; the app already checks at start and asks. | Test on Windows 10 |
| Engine, hotkey, capture | `llama-server.exe` child, global hotkey, UI Automation, Ctrl+C fallback | Allowed with the `runFullTrust` capability (the Store asks why we need it) | Test; write the reason |
| Version | `0.1.<run>` | Four parts with a last part of 0: `0.1.<run>.0` | Build script |
| Identity | `dev.omikhan.textexplainer` | The Store assigns the package name and publisher. The app's own identifier (and its data folder name) stays the same. | Manifest values from Partner Center |

If someone has both the GitHub version and the Store version installed, both try to take
the same shortcut. The single-instance plugin may already stop the second one from running.
Test this, and say in the FAQ that only one should be installed.

## Steps

Each step ends with a check that passes.

0. **Owner: Partner Center (blocks only the real submission).** Sign up at
   https://storedeveloper.microsoft.com > Get started for free > Individual developer, with a
   personal Microsoft account, and pass the identity check (government ID and a selfie on a
   phone, so only the owner can do it). Then Apps and games > New product > MSIX or PWA app,
   and reserve the name "Plainly" (if it's taken: "Plainly Reader" or similar).
   In Product identity, copy `Package/Identity/Name`, `Package/Identity/Publisher` and
   `Package/Properties/PublisherDisplayName` into the repo (they're public, not secrets).
   Steps 1 to 3 use placeholders until then.
1. **Done (3 December 2026): a package that installs.** Manifest template and a staging script
   (`scripts/build-msix.ps1`): copy `Plainly.exe` and `resources\` from the Tauri build
   into a staging folder with the same layout the NSIS installer makes, add the logo
   assets, fill in the version, run `makepri` and `makeappx pack`. Check: on a Windows
   runner, sign the package with a throwaway self-signed certificate, install it with
   `Add-AppxPackage`, start it, and see the "Plainly started" log line with the engine
   and dictionary found (the log is in the package's data folder now).
   Result: workflow "Store package (MSIX)", run 46988415107. A 35.5 MB package (version
   0.1.2.0) installed into `C:\Program Files\WindowsApps`, started through its package
   identity, and logged `engine_found=true dictionary=true hotkey_registered=true`, with the
   updater off. The files are `src-tauri/windows/msix/AppxManifest.xml`,
   `scripts/build-msix.ps1`, `scripts/smoke-msix.ps1` and `.github/workflows/store.yml`.
2. **Built (3 December 2026), waiting on its Store smoke run: packaged mode in the app.**
   `src-tauri/src/store.rs` with `te_win::is_packaged`. Start with Windows uses the
   package's startup task (declared in the manifest, `PlainlyStartup`, off until the person
   turns it on: the app never turns it on by itself, and the switch shows what Windows has).
   A sign-in start through the task keeps the window in the tray like `--autostart`. The
   7-day trial: the app reads its Store licence at start and hourly (Windows answers from
   its own cache; the app sends nothing); once the trial is over the main window shows "Your
   free week is over" with the Store page, and the shortcuts open that window instead of the
   card. About says the Store updates it, with the trial's days left. The Store identity
   (`OmiKhan.PlainlyReadAnything`) is in `store.yml`. Check: the smoke test requires
   `packaged=true`, the startup task read (off) and the licence read (Full for a test
   package); journeys cover the trial screens in the mock (`?store=trial|ended`).
3. **CI.** A manual workflow, "Store package", builds the MSIX (unsigned, for upload) and
   a test-signed copy that is smoke-tested like the installer (`smoke-windows.ps1` grows an
   MSIX mode). The artifact is the `.msixupload`/`.msix` for Partner Center. It doesn't
   run on push, so `main`'s download is unaffected.
4. **Store listing (with the owner).** A privacy page at plainly.omikhan.com/privacy (no
   data leaves the computer except the downloads, update checks and web tabs listed in
   `CLAUDE.md`). The generative AI declaration: the model runs on the computer, answers
   go through the language and meaning guards, and the card says AI answers can be wrong.
   Age rating questionnaire. The `runFullTrust` reason (reads the selected text in other
   apps through UI Automation, global shortcut, runs the local engine). Description and
   screenshots from `docs/marketing/` (screenshots are still blocked on the owner's real-PC
   test). Check: every required field in Partner Center is filled.
5. **Owner's test, then submit.** The owner installs the test-signed MSIX on the laptop
   and goes through `docs/testing/windows.md` plus: start with Windows, a model download,
   uninstall. Then the owner uploads the package and submits. Certification usually takes
   a few days. Later, `msstore publish` can upload from CI; skip that until updates are
   frequent.

## Decisions that belong to the owner

- **Price: decided (owner, 3 December 2026).** $4.99, buy once, updates included forever,
  through the Store's own payments (Microsoft keeps 15%; no licence code in the app). The
  GitHub installer stays free (MIT), so the website and README must say so plainly: free on
  GitHub, $4.99 on the Store for the signed install and Store updates. Needs the payout and
  tax profile in Partner Center first. Not checked yet: whether payouts reach Bangladesh.
  A free trial of 7 days (owner, same day): Windows doesn't stop a packaged desktop app
  when its trial ends, so the app checks its Store licence (`Windows.Services.Store`) and,
  once the trial is over, shows "Your trial has ended" with a way to buy, with the shortcut
  off until it is bought. Partner Center: Pricing and availability > Free trial: 7 days.
- **Uninstall deletes the word book** in the Store version. Accept it (the word book
  already exports to CSV and Anki; the FAQ says so), or keep the word book somewhere
  Windows doesn't remove (Documents), which is less tidy.
- **Which download to point to.** Recommended: the website and README offer "Get it from
  Microsoft" first and keep the GitHub installer as the second link.

## Not checked yet

- Current Store policy text on self-updating desktop apps (we turn the updater off in the
  Store build, so this matters only if that changes).
- Where `settings.json` (`%APPDATA%`, roaming) lands in the package (the spike's first run
  hadn't written it yet), that a model download works there, and whether the startup task
  is removed on uninstall. Step 2 finds out.
- Whether identity verification supports Bangladesh (Microsoft says "nearly 200 markets"
  without a list).

## Sources

- Sign-up for individuals: https://learn.microsoft.com/windows/apps/publish/partner-center/open-a-developer-account
- Free registration for individual developers, Windows Developer blog, 10 September 2025:
  https://blogs.windows.com/windowsdeveloper/2025/09/10/free-developer-registration-for-individual-developers-on-microsoft-store/
- Code signing options (the Store signs MSIX; MSI and EXE must be signed by the publisher):
  https://learn.microsoft.com/windows/apps/package-and-deploy/code-signing-options
- Tauri and the Microsoft Store: https://v2.tauri.app/distribute/microsoft-store/
- winapp CLI guide for Tauri: https://learn.microsoft.com/windows/apps/dev-tools/winapp-cli/guides/tauri
- Startup tasks for packaged apps:
  https://learn.microsoft.com/uwp/api/Windows.ApplicationModel.StartupTask
- MSIX product declarations (generative AI):
  https://learn.microsoft.com/windows/apps/publish/publish-your-app/msix/product-declarations
- Store Developer CLI (`msstore`): https://learn.microsoft.com/windows/apps/publish/msstore-dev-cli/overview
