# Testing the Store version on a real PC

Do this before pressing **Submit for certification** (`docs/STORE_PLAN.md`, step 5). The
Store package is the same app as the GitHub installer, but Windows runs it differently: it
installs into a protected folder, keeps its data in the package's own folder, and starts it
at sign-in through a "startup task" instead of a Run key. CI already checks that it installs
and starts; this checks the parts only a person at a desktop can. About 20 minutes. Note
anything that fails, with the log (Plainly, About, **Open logs folder**, `app.log`).

What it can't check: the free trial and buying. A test copy isn't signed by the Store, so it
counts as bought. Those get checked after the Store version is live.

## Before you start

- [ ] Quit Plainly from GitHub if it's running (its tray icon, **Quit Plainly**). If its
      **Start with Windows** is on, turn it off for now, so the restart test below shows
      only the Store copy.

## Install

1. GitHub, **Actions**, **Store package (MSIX)**, **Run workflow** (on `main`). When it's
   green (about 10 minutes), open the run and download **Plainly-msix-test** under
   Artifacts. Unzip it.
2. In that folder, click the address bar, type `powershell` and press Enter. Then run:

   ```powershell
   powershell -ExecutionPolicy Bypass -File .\install-test-msix.ps1
   ```

   Windows asks once for administrator rights: that step trusts the test certificate.

- [ ] It says "Installed OmiKhan.PlainlyReadAnything_…".
- [ ] The Start menu has **Plainly** with its logo. It opens the main window.

## First run and a model

- [ ] First run looks the same as the GitHub version.
- [ ] A model downloads and finishes. Where did it go? `____` (search File Explorer for
      `.gguf`). The install folder is read-only, so it's in the data folder: either
      `%LOCALAPPDATA%\Packages\OmiKhan.PlainlyReadAnything_…` or, if the GitHub copy made
      it first, `%LOCALAPPDATA%\dev.omikhan.textexplainer`.
- [ ] **Explain this paragraph** works.
- [ ] Did it already know your GitHub copy's settings or saved words? `____` (Either answer
      is fine. Windows lets a packaged app use a data folder that already existed, and gives
      it a private one otherwise. Write it down, because it decides what the FAQ says.)

## About

- [ ] It says "Plainly updates through the Microsoft Store." with no free trial line (a
      test copy counts as bought).
- [ ] There is no **Check for updates** switch.

## The card

Try each in **Notepad**, **Edge** and a **PDF** in Edge:

- [ ] Select a paragraph, press **Ctrl+Shift+Space**: the card appears next to it, and
      Notepad keeps your typing.
- [ ] **Explain with AI** rewrites it. Close the card: within a few seconds
      `llama-server.exe` is gone from Task Manager.
- [ ] **Ctrl+C twice** quickly opens the card too.
- [ ] A single word shows the dictionary entry.
- [ ] Copy something first, use the shortcut, then paste: you get your **original**
      clipboard back.
- [ ] A web tab (Google) loads and you can type in its search box.
- [ ] Save a word, then **Words**, **Export CSV**: the save dialog opens and the file is
      written where you chose.

## Start with Windows (the part that's different here)

- [ ] Settings, turn **Start with Windows** on. If Windows asks, allow it.
- [ ] Task Manager, **Startup apps**: Plainly is listed and **Enabled**.
- [ ] Restart the PC: Plainly is in the tray and the main window does **not** open. The
      shortcut works.
- [ ] In Task Manager, Startup apps, **Disable** Plainly. Quit Plainly (tray icon) and
      start it again from the Start menu: its **Start with Windows** switch now shows
      **off** (it reads what Windows has when it starts).
- [ ] Turn the switch on in Plainly: it says "Windows has Plainly's start-up turned off.
      Turn it on in Settings, Apps, Startup." (Windows doesn't let an app undo what you
      turned off.) Turn it back on in Task Manager instead: the switch follows on the next
      start.

## Uninstall

- [ ] Settings, Apps, Installed apps, **Plainly: Read Anything**, Uninstall. It goes
      without errors.
- [ ] `llama-server.exe` and `Plainly.exe` are gone from Task Manager.
- [ ] The `Packages\OmiKhan.PlainlyReadAnything_…` folder is gone. Is the model you
      downloaded gone? `____` Are your saved words gone? `____` (Windows deletes a package's
      private data with it, but not a folder that existed before. Whether to keep the
      words somewhere safer is still the owner's call, `docs/STORE_PLAN.md`.)
- [ ] Plainly is gone from Task Manager's Startup apps.
- [ ] Remove the test certificate:

   ```powershell
   powershell -ExecutionPolicy Bypass -File .\install-test-msix.ps1 -Uninstall
   ```

Always uninstall the test copy before installing Plainly from the real Store: they share the
same name, so Windows won't install one over the other.

## Numbers (write them down)

- Shortcut to card: ____
- First words of the rewrite (model loaded): ____
- Laptop model, CPU, RAM: ____
