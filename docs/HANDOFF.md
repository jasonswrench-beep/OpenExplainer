# Handoff for a new AI assistant session

Written 2026-10-18 by the AI assistant session that designed OpenExplainer and built Steps 1 to 3a from the cloud.
That session could not compile Windows code, so the work moves here, to a session on Jason's PC.

## Who you are working with

Jason S. Wrench. He is not a programmer and does not use a terminal or Python. Everything he needs to run must be a
double-click `.bat` file, and explanations must be in plain language. He is on Windows 11 x64 (the ARM build is untested).
He pastes errors and screenshots back, so make failures print something readable and keep the window open (`pause`).
No em dashes in prose. When a choice could go either way, ask.

## What OpenExplainer is

A free, open-source (Apache 2.0) desktop tool for making still-image tutorials and how-to books from screen captures.
The first planned book documents OpenStage Author and uses numbered procedures, lettered screenshot callouts, an appendix and an index. OpenExplainer has its own repository and build.

The full design and the ten-step build list live in two Docs files (they may not be readable from here; this note is the summary):
- Design spec: https://claude.ai/code/artifact/82e1a1c1-bbeb-4c44-8b5a-106fac062540
- Build to-do list: https://claude.ai/code/artifact/006c0032-30d3-4dd7-9fbf-ae8ecf82cddd

## Decisions already made

- TypeScript with a Tauri shell. Rust only where native Windows capture needs it. No Python anywhere in the product.
- Windows first; build for ARM and x64.
- Still images only. No video.
- Primary output: printed book (tagged PDF and Word). After that: help site (HTML), JSON with images, Markdown.
- Also short step-by-step guides in two layouts: (a) picture on top, text below; (b) up to three pictures on the left, text beside.
  One task per guide by default, with the option to hold several or combine small tasks.
- Optional yellow click highlight (per capture type, adjustable size, color, see-through level), drawn from the stored click position.
- Simple drawing tools: arrow, text box (white background by default), rectangle, numbered marker. Colors changeable, saved named
  styles (for example a red box with white lettering). Stored as shapes beside the picture, never burned in.
- Contrast checker always on, as a WARNING ONLY (bad contrast may be deliberate). Accessibility check before export is optional, never required.
- AI help is optional. Default: local Qwen 3.5, downloaded during first install (progress, resume, cancel). Or the author's own key for
  a hosted AI service. Everything must work by hand with no AI. An MCP server lets assistants read a project, add and draft topics, and run exports.
- OpenStage code: starts with none. Copy only what is clearly useful, small and marked, and credit it in `NOTICE`.
- Callout letters belong to pictures; numbers belong to procedure steps.
- Status is never color alone (word plus symbol).
- The app icon (given by Jason, 2026-10-22, "going forward this is the icon for the software"): a yellow open viewfinder with a capture circle and an extended upper-right corner on a navy rounded tile. The source is `src-tauri/icons/app-icon.svg` (kept exactly as Jason supplied it; its title and description say "OpenCapture", which is not this product's name, so ask before renaming anything).
  The PNG, ICO and ICNS files beside it are made from it with `npx tauri icon src-tauri/icons/app-icon.svg` (the tool takes an SVG directly, so no PNG is needed); only the ones the Windows build uses are kept (`icon.png`, `icon.ico`, `icon.icns`, `32x32.png`, `128x128.png`, `128x128@2x.png`, listed in `tauri.conf.json`). The Store, Android and iOS sizes are not kept; make them when those targets exist.

## State of the code (all on main)

Done and tested on Jason's PC (x64): Steps 1 and 2: app shell, licence checker, project model, chapter tree with numbering and status,
one-file project package (`.openexplainer`), variables dialog, template choice, find and replace in titles, Save and Save as.
Step 3a: format version 2, pictures per topic, import of PNG and JPEG screenshots with a required description prompt, picture list.
Step 3a was tested by unit tests only (19 pass) and not yet by Jason in the app.

Layout: `src/project/*` (model, migrate, files, zip, package, image, disk), `src/main.ts` (UI), `src/dialogs.ts`,
`tests/*.test.ts` (run `npm test`, uses Node's type stripping, no extra tools), `tools/check-licences.mjs`,
`src-tauri/` (Tauri shell; permissions in `capabilities/default.json`), `docs/format-spec.md`.
Double-click scripts: `Run OpenExplainer.bat`, `Check Licences.bat`, and for the capture helper (see `docs/capture-helper.md`) `Test Helper.bat`,
`Test Window List.bat`, `Test Window Capture.bat`, `Test Region Capture.bat`. The helper is its own program in `capture-helper/` (Rust, 39 tests) and is
not yet used by the app.

## Lessons already learned (save yourself the time)

- Tauri permissions are compiled into the app. After editing `src-tauri/capabilities/default.json`, touch `src-tauri/build.rs` or the old
  permissions stay and saving fails with "not allowed".
- `vite.config.ts` must ignore `**/src-tauri/**` in the watcher, or Vite crashes on locked Rust build files.
- Use `npm.cmd`, not `npm` (PowerShell blocks the .ps1 shim). The run script already does.
- OpenExplainer must never capture its own window.

## Step 3b, the Windows capture helper: parts 1 to 6 are done, 7 is next

Goal (from the to-do list): capturing a program that has stopped responding never freezes OpenExplainer.

Done on 2026-10-18 by the session on Jason's PC (Windows 11 x64), and tried there. Read `docs/capture-helper.md` for the
messages, the error codes, and what was and was not tried.
1. A separate Rust program in `capture-helper/` (its own `Cargo.toml` with an empty `[workspace]`, so it is not part of the Tauri crate and
   a helper error cannot break the app build). The app starts it as a child process and talks to it with one JSON line in, one JSON line out.
2. `list-windows`: titles, programs, rectangles, minimized and not-responding flags, display scale. It follows the Alt+Tab rule and leaves out
   its own program and the program that started it.
3. `capture-window`: PrintWindow first, a screen copy if that gives nothing, and the reply says which was used. Invisible window borders are
   trimmed. Tried with two monitors, a window with another in front, a minimized window (plain message), a closed window, the app's own window
   (refused), a program that stopped responding (a picture in about 30 ms; Windows' "Ghost" stand-in window counts as the window), and an Edge window.
   Double-click tests: `Test Helper.bat`, `Test Window List.bat`, `Test Window Capture.bat` (they run `tools/capture-helper-test.mjs`).
4. `list-screens` and `capture-region` (2026-10-18). `list-screens` gives each screen's position (negative for a screen left of or above the
   main one), size and scale. `capture-region` takes four numbers in real screen pixels on the whole desktop and makes a screen copy. It refuses a
   rectangle with no size, one that is not entirely on the screens (the gap between two screens counts as off-screen), and one where a window of
   OpenExplainer (the helper's own program, its parent, or any `exclude_pids`) is really showing, which is the "never captures itself" rule for
   regions. Tried with exact colours on both screens; double-click test: `Test Region Capture.bat`. The drag-to-select overlay is NOT built (the
   handoff said "later"); it will need a window of its own and the same keyboard and screen reader rules as everything else.

5. The app side (2026-10-18): `src-tauri/src/capture.rs` runs the helper on a background thread with a 20-second limit and stops it on timeout or Cancel;
   a small always-on-top Cancel window (`capture-bar.html`, kept out of screen copies) is shown and the main window hidden while it runs, and both
   are restored however it ends; `src/capture/` holds the plain wording and the rule that a failed capture changes nothing; a plain *Capture a window
   into the selected item* button (Pictures section) lets it be tried. The helper learned to look through windows kept out of screen copies.
   Tried in the real window (development build driven through its debugging port): a normal capture, a frozen program, five ways to cancel, the
   time limit, a closed window, a helper that never answers, a missing helper. See `docs/capture-helper.md`, "What the app does". Test counts:
   helper 39, app shell 10, TypeScript 13 new (30 pass, 2 old `python3` ones fail on this PC).

6. The Capture dialog (2026-10-18): one dialog, *Capture into the selected item*, for **a window** (list box, refresh, and a *Bring the window to the
   front first* tick box that is off unless ticked) or **a rectangle of a chosen screen** (a Screen list, four boxes counted from that screen's top
   left corner, *Use the whole screen*). Mistakes in the boxes are explained next to them in plain words and the dialog stays open
   (`src/capture/region.ts`, tested). The helper's `capture-window` took an optional `activate` (makes the window active so its title bar is not grey;
   black title text 0 with it, grey 145 without). Pictures get `source.kind` `window` or `region`; no format change. Tried in the real window: both
   screens to the exact colour, the whole screen (size only), mistakes, labels, bring to front, and the part 5 checks again.
   **Select on the screen** (2026-10-18, Jason chose the snapshot approach): a button in the rectangle part of the dialog takes a snapshot of the chosen
   screen, shows it full screen in its own window (`selection.html`, `src/selection.ts`, rules and tests in `src/capture/selection.ts`), and the picture is
   cut from that snapshot by a new helper command `crop-picture`. Mouse (draw from outside, move inside, corner handles), keyboard (arrows, Shift resizes,
   Control x10, Enter, Escape) and the four number boxes work together, with a live region and a written size. Fail-safes: Escape, Cancel, window close,
   a 5-second start limit, a vanished window counts as Cancel; snapshots are deleted on every path and old ones swept at start. Tried in the real window
   on screen 2 (see `docs/capture-helper.md`). Counts: helper 47, app shell 13, TypeScript 67 (65 pass; the 2 old `python3` ones fail on this PC).
   **Wait before capturing** (2026-10-19, Jason asked for it): a box in the Capture dialog, 0 to 60 seconds, for a window, a typed rectangle and
   Select on the screen. The shell hides the app, shows the Cancel window as a count-down, waits (cancellable at once), and only then starts the helper
   or takes the snapshot, so the 20-second limit starts after the wait. During a wait the Cancel window does NOT take the keyboard (so a menu the author
   opened stays open); Alt+Tab then Esc cancels from the keyboard. A menu is a window of its own, so a *window* capture leaves it out: use a rectangle or
   Select on the screen (the dialog says so). The last wait used is kept until the app closes. No format change. Tried in the real window (see
   `docs/capture-helper.md`). Counts: helper 47, app shell 16, TypeScript 72 (70 pass; the 2 old `python3` ones fail on this PC).

Still to build, in this order, testing each on this PC (6 left two things for Jason to decide, see "Still open"):
7. Then click-by-click capture: low-level mouse hook, a still picture per click, and Windows UI Automation details of the clicked item
   (name, role, accelerator/hot key, description, position). NEVER store password fields. Store the click position so the highlight can be
   added or removed later. Plan agreed in words with Jason on 2026-10-19 ("Change and continue"), in four parts:
   a. **Format version 3 (DONE 2026-10-19)**: a picture can hold a click note (`click`: position in picture pixels, button, double, and a `target`
      with name, role, accelerator key, access key, description, outline). A password box is reduced to `{password: true}` and anything off the list
      (such as text typed in a box) is dropped, both when a project is opened and when it is saved (`src/project/clicks.ts`). Migration 2 to 3 adds
      nothing. `describeClick` says a click in plain words. Tests in `tests/clicks.test.ts`; `docs/format-spec.md` updated. Counts: helper 47, app
      shell 16, TypeScript 83 (81 pass; the 2 old `python3` ones fail on this PC).
   b. **The helper watches clicks (DONE 2026-10-19)**: `watch-clicks` and `stop-watching` (see `docs/capture-helper.md`). Jason's answers: a picture of
      the WHOLE screen the click was on, taken just before the program reacts (the hook holds the click back about 40 ms to copy the screen),
      a session ends by itself after 10 idle minutes (default; plus a 200 click safety limit I added), and names are kept only for buttons, menus
      and similar controls (not list items). My judgment on top: tabs and links also have their names withheld (page titles, link text); one
      list, `details_allowed` in `capture-helper/src/clicks.rs`, to change that. A password box is only `{password: true}`. Clicks in the app's own
      windows (the Stop button) are ignored. A double-click is one step. Events are JSON lines with an `event` and a `watch` field. Files:
      `capture-helper/src/clicks.rs` (rules, 13 tests), `watch_windows.rs` (hook, UI Automation, saving), `Test Click Capture.bat`. Counts: helper 60,
      app shell 16, TypeScript 83 (81 pass).
   c. The app side: a third choice in the Capture dialog, "Click by click", with an always-visible Stop window (it must be kept out of screen
      copies, like the Cancel window, and the app must keep the helper's events coming while it hides itself). The shell needs a streaming version
      of `run_helper` (the current one is one request, one reply).
      **First half DONE 2026-10-19**: the shell runs a whole session (`src-tauri/src/capture/clicks.rs`: `watch_clicks`, `stop_clicks`,
      `click_session_status`, tested with a pretend helper), the Stop window (`click-bar.html`, `src/click-bar.ts`), and the TypeScript client
      (`client.watchClicks()`, `src/capture/clicks.ts`, 13 tests). Tried in the real window with real clicks (see `docs/capture-helper.md`).
      Counts: helper 60, app shell 25, TypeScript 96 (94 pass; the 2 old `python3` ones fail on this PC).
      **Second half DONE 2026-10-19** (Jason said yes to my defaults): the *Click by click* choice in the Capture dialog (explanation, wait box hidden,
      button *Start capturing clicks*) and the review list after Stop (`reviewClicksDialog`, rules in `src/capture/review.ts`, 6 tests): every click in
      order with its picture, the click in words, a *Keep* tick, and a description box that starts EMPTY with a button the author presses to use the
      click's words; Enter moves to the next box; OK adds the kept pictures to the selected topic in click order as `source.kind` `click` with the
      `click` note; throwing away asks first. Tried in the real window. Counts: helper 60, app shell 25, TypeScript 102 (100 pass; the 2 old
      `python3` ones fail on this PC).
   d. **Format version 4 DONE 2026-10-19** (Jason's answers to my four questions: capture type means where a picture is used, Book or Quick guide, so the
      project keeps `highlight: { book, guide }` with `show`, `size` (percent of the picture's width), `color`, `seeThrough` (starting look: yellow,
      40 percent see-through, 3 percent, off for the book and on for a quick guide), kept IN THE PROJECT; and each picture may have its own
      `highlight { show?, x?, y? }`: follow the project, always, never, and a moved circle). Rules in `src/project/highlight.ts` (12 tests), migration
      3 to 4, `docs/format-spec.md` updated.
      **The editor side DONE 2026-10-19**: the circle drawn over thumbnails (SVG in picture pixels), click details in the picture list, *Click circle
      settings* (`highlightDialog`, with a live sample and ready-made colours), the Book / Quick guide preview choice, and per picture *Follow the
      project setting / Always show / Never show* and *Move the circle* (`moveCircleDialog`). Tried in the real window. Counts: helper 60, app
      shell 25, TypeScript 121 (119 pass; the 2 old `python3` ones fail on this PC). NOT done: drawing the circle in an export (the book, a quick
      guide) with the same rules (`circleFor`), and saving then opening a project with these settings through the app's own Save and Open.
      Original wording: showing click notes in the picture list (the kind of item, the shortcut keys), then the yellow click highlight drawn from the stored position
      (per capture type, adjustable size, colour and see-through level, from Jason's design). NOT built. Also not done for click pictures: the picture
      list shows only the name and the description, and Save and Open of a project with click pictures were not driven through the real app (the
      format and its unit tests cover them).
   Jason answered the four questions for b on 2026-10-19 (see b). Still to ask before c: what the author sees for each click picture (a review
   list to describe each picture, or one at a time), whether the Stop window also shows the click count, and where the steps go (one topic, one
   picture per step).

Reference (read only, for ideas, not for copying wholesale): OpenStage's Rust capture crates under `D:\Documents\OpenStage\capture\crates\` on this
PC (the first version of this note said `%USERPROFILE%\OpenStage`, which does not exist here) (`openstage-capture-windows`, `-protocol`, `-project`,
`-render`, `-cli`) and its `docs/decisions/0001-screen-capture.md`. Nothing was copied from it for parts 1 to 3: its window listing says it was
only type-checked, never run, so the helper's was written fresh and tried for real.
Do not adopt copyleft recorder code. Any Rust crate must be permissive; `tools/check-licences.mjs` now covers
`capture-helper/Cargo.toml` as well as `src-tauri/Cargo.toml`.
Known limit: apps like Notepad expose little accessibility data, so labels come back generic. The later AI drafting step gives them real names.

Also check ARM: build the helper for `aarch64-pc-windows-msvc` as well as x64, even if Jason can only run x64 today. Rust on this PC has only the
`x86_64-pc-windows-msvc` target, so adding ARM (`rustup target add aarch64-pc-windows-msvc`) is a download that needs Jason's yes.

Lessons from parts 1 to 4:
- Windows may leave gaps between screens set at different heights (here 7 pixels beside the higher screen), so "inside the whole desktop" is not
  the same as "on a screen". Check a region against each screen's own rectangle (`covered_by` in `capture-helper/src/pixels.rs`).
- A region copy leaves out the helper's own program and the program that started it (the app, as its parent), plus any `exclude_pids`. The helper decides
  by what is really showing at points in the overlap, not by overlap on paper, so a window hidden behind another one does not count. When the helper is
  started by something other than the app (a test tool), name the pretend app in `exclude_pids`.
- Windows PowerShell passes a bare `-50` to a function as text, which the helper rightly refuses as not a number: type the parameters (`[int]`).
- A test tool reading typed answers with a new reader for each question loses lines when input is piped from a file; use one reader for the run.
- When a program stops responding, Windows puts a stand-in window of class `Ghost` in front of it, titled "... (Not Responding)", owned by a
  different process. A check for "is this window in front?" must count that stand-in as the window.
- `PrintWindow` pictures only the one window. A program's modal dialog is a separate window and is not in it (Edge's sign-in dialog dimmed the page
  and was not in the picture). Owned dialogs are also not in the window list, because the list follows the Alt+Tab rule.
- Test with made-up windows, not the author's own: a tiny program built with the `csc.exe` that ships with Windows made a clean target. PowerShell
  `Start-Process -WindowStyle Hidden` hides the target's first window too, and Windows PowerShell 5.1 strips the quotes from JSON passed to a program.
- A fresh Edge profile can sign in with the PC's account and start syncing by itself, so do not use Edge for test windows.

Lessons from part 5:
- Tauri's `#[tauri::command] fn` (not `async`) runs on the thread that draws the window, so anything that waits must be an `async fn` that hands the
  waiting to `tauri::async_runtime::spawn_blocking`. Window changes (hide, show, make a window) are safe from that background thread.
- `WebviewWindowBuilder::content_protected(true)` sets Windows' "exclude from capture". A window with it is left out of screen copies (BitBlt too, not
  only recorders), which is how the Cancel window can be always visible and never in a picture. The helper's own-window and in-front checks look through it.
- Do not pass a query string in `WebviewUrl::App("page.html?x=1")` (it may be encoded); pass values with `initialization_script` instead.
- A second Tauri window can call the app's own commands (`invoke`) without being listed in `capabilities/default.json`: capabilities only gate
  plugin and core commands. Nothing was added to the permissions.
- The real window can be driven for tests: start `npm.cmd run tauri dev` with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222`, then
  talk to `http://127.0.0.1:9222/json` targets over a WebSocket (Node 24 has `WebSocket` built in). A page of its own window (the Cancel window) is a
  second target. `tauri dev` rebuilds and restarts the app when a Rust file changes.
- A window you capture right after the app had focus may show a greyed title bar (inactive). Part 6 added the *Bring the window to the front first*
  choice (the helper's `activate`), off by default.

Lessons from Select on the screen:
- A full-screen always-on-top window must have every way out: Escape, a Cancel button, the window's close, a start limit that closes it if its page never
  reports in (the app, not the page, enforces it), and a vanished window counted as Cancel. Keep it in the taskbar so Alt+Tab still finds it.
- Show the snapshot at `natural size / devicePixelRatio` and convert mouse positions back with the same ratio: the window is sized in real pixels
  (`set_size(PhysicalSize)`), so at 150 percent the page is 1280 pixels wide for a 1920 pixel snapshot. Only 100 percent was tried.
- Dragging inside the current rectangle moves it, so a big starting rectangle makes drawing a new one awkward: the start is a smaller centred rectangle
  and the instructions say to drag from outside.
- A test driver must wait for a page to finish loading before asking it questions (a connection can open before the DOM exists), and must close a
  selection window it leaves open, or every later scenario fails.
- Killing the app while the selection window is open leaves the snapshot in `%TEMP%\openexplainer-capture`; the startup sweep removes it after an hour.

Lessons from part 6:
- `SetForegroundWindow` from the helper worked, both from a test tool and from inside the app. Wait about 150 ms after it for the window to repaint
  as active. Do not do it for a program that is not responding.
- In a test driver, a frozen test window is only "frozen but not yet flagged" for 5 seconds. Start the capture 1 to 2 seconds after the freeze begins
  (hang after 4 seconds, wait about 4.8 seconds, then click), or the helper takes its quick route and the Cancel window is gone before a test can find it.
- A test that starts its own helper to look at windows will itself be counted as a "capture helper still running": check for leftover processes by who
  started them (parent process id), not by name alone.
Lessons from the editor:
- The page is drawn again only when the topic, its title or its pictures (or their descriptions) change, never while typing: a redraw on every key would take the keyboard from the box. `renderPictures()` in `src/main.ts` asks the editor to refresh, and the editor compares a key.
- A button that becomes disabled after it is pressed (Move up on the first block) must hand the keyboard to the other one, or the keyboard falls to the page.
- The properties pane is redrawn on every edit (`changed` also calls `renderProperties`), so its word count follows typing.
- Node-side regular expressions in the scratch tests must not double their backslashes; only the ones inside page.eval template strings do.

Lessons from the loose ends (2026-10-19):
- **Windows' own Save and Open dialogs cannot be driven reliably from a test.** What was learned: they are children of the app's main window in the
  accessibility tree (not top-level), their File name box is a ComboBoxEx32 > ComboBox > Edit (control id 1148), the buttons are classic controls (Save or
  Open id 1, Cancel id 2) that do not support Invoke, and the box swallows letters that are posted or typed too fast while its auto-complete is open
  ("Jason" arrived as "Jaon"), and ignores text set with WM_SETTEXT. Worse, the dialog then uses its default name and asks "Untitled project.openexplainer
  already exists. Do you want to replace it?" in the folder it opens in, which is where Jason's real files are. NEVER answer Yes to that question from a
  test; close the dialog by restarting the dev app. A test that needs a file path has no safe way in, so the file round trip is tested inside the window
  with `packProject` and `unpackProject` on a project built from real captured pictures, and the dialogs remain a manual check for Jason: capture a few
  clicks, Save as, make a new project, Open the saved one, and check the pictures, the circle settings and each picture's circle choice came back.
- The fs plugin only allows paths the dialog picked (`forbidden path ... allow-write-file`), so a page cannot write a test file itself.
- A plain `<dialog>` in the app's window had one Tab stop on nothing between the last control and the first. `wrapTab` in `src/dialogs.ts` closes it for
  every dialog. The keyboard pass is a scenario that sends real key events (`rawKeyDown` then `keyUp`, so the browser does its default action).
- A screen reader was not run. It cannot be run from here.

Lessons from the click circle:
- `circleFor` (`src/project/highlight.ts`) is the one place that decides whether and where a circle goes and how big and see-through it is. The
  editor and the settings sample use it; an export must too, so the book and the editor can never disagree.
- A percent see-through must be rounded to two decimals as a fraction (75 gives 0.25). One decimal drew 0.3.
- A text box that edits a number should say the allowed range in its label, and the check function should explain a mistake with the typed text in
  quotes ("big" is not one) and say which box it is in, as for the rectangle boxes.
- A test scenario that changes settings leaves them changed for the next run in the same app session: restart the app between runs.
- `Page.captureScreenshot` clip coordinates are page coordinates, so add the scroll offsets to a bounding box taken after scrolling.

Lessons from the click dialog and review list:
- Injected test clicks are real mouse movements, so a person using the PC at the same time can move the pointer between `SetCursorPos` and the
  click and land it on their own program. A run that finds the wrong row is not an app bug: repeat it, and never look at pictures unless every click
  in the list is the test's own (the review-list picture was only taken when the list had exactly the three test clicks).
- `Enter` inside a text box in a `<form method="dialog">` presses the first submit button. In the review list that would add every click, so Enter
  in a description moves focus instead.
- A modal dialog's `cancel` event (Escape) can be turned into a question with `preventDefault()`; the browser still closes it on a second Escape
  without a key press in between, so there is no keyboard trap.

Lessons from click by click (part 7c, first half):
- A session records EVERY click on the screen, including the person's own while a test runs. Tests must look only for their own clicks (by
  name) and must never print the notes of clicks they did not make: one early run printed a button name from Jason's own browser. The pictures
  are held in memory and deleted unseen.
- A newly opened window may not be hidden-main yet when a test first sees it: the Stop window appears a few milliseconds before the main window is
  hidden, so wait a moment before checking.
- The Stop window is opened with `.focused(false)` like the Cancel window during a wait, and a child module of `capture.rs` can use its private items
  (`HelperRun`, `CaptureState`, `Choreography`), which is why click code lives in `capture/clicks.rs` and not a sibling file.
- A small window needs its height checked as a picture (a scroll bar showed at 200 pixels; 250 is right for the text).

Lessons from click by click (part 7b):
- A low-level mouse hook only works while its thread keeps taking messages, and Windows removes a hook that holds a click too long (about 300 ms),
  so the hook thread only copies the screen; Windows UI Automation runs on its own thread (it can hang on a stuck program) and PNG saving on a third.
- The helper's stdout is now shared by the main thread and the click threads, so every line goes through `protocol::send_line` (one lock). Do not
  hold `stdout().lock()` for a whole loop again.
- To test real clicks, inject them with `mouse_event` from a script (they pass through the hook). Make the made-up window react on MouseDown, then
  a picture that still shows the old state proves the picture was taken before the program reacted. Test windows go on the second screen, topmost, so
  a stray click can never land on Jason's own programs. The pointer moves by itself during these tests.
- C# test windows: `AccessibleDescription` does not come through UI Automation's help text, so `description` was never seen in a test.
- `csc.exe` options from Git Bash need a dash (`-nologo`, `-out:`), not a slash, or bash turns them into paths.

Lessons from the wait:
- The Capture dialog remembers the last wait for the rest of the app session. A test that does not set the box itself inherits the old number: after
  my wait tests the frozen-program and time-limit checks "failed" (a 5-second wait lets a frozen window become a stand-in "Ghost" window, which
  captures fine). Set the wait box in every test, or restart the app between groups of tests.
- A pop-up menu closes when the program that owns it is deactivated, and even a tap on Alt (the trick used to bring a test window forward) closes it.
  Make the menu appear during the wait, after any activation. A pixel check of "not the window colour" passed once for the wrong reason (black text
  under where the menu should be): look at the pictures of anything visual.
- A test cannot move the keyboard to a window just by calling `SetForegroundWindow` from a background script; a tap on Alt first lets it. The checks
  print only the program name of the window that has the keyboard, never a window title, so nothing of Jason's own windows is shown.
- PowerShell on this PC refuses to run scratch `.ps1` files unless started with `-ExecutionPolicy Bypass`.
- Never put a backslash-n inside a string in a script written through a shell here (it turns into a real new line): use `String.fromCharCode(10)` or
  write the file with a file-writing tool.

## Step 4, Editor and callouts (started 2026-10-20)

Jason's answers (2026-10-20): the page is edited as a **block editor** (each paragraph, step and callout box is its own labelled text box with Add, Move up,
Move down and Delete; not a free-flowing word-processor, which is harder to make accessible and to export); text has **plain text plus a few marks** (bold,
italic and a "control name" mark, typed as `**bold**`, `*italic*`, `[[Control name]]`); build **the page text and the three panes first**, then lettered
callouts and picture views. The design (the "OpenExplainer Design Spec", section 6) says: three panes (tree left, page middle, properties right) with a
preview tab for print and one for the help site; procedures are numbered steps with an optional picture and callout and a result line; callout boxes are
Design Tip, Caution, Bright Idea, Power Tip, Time Saver and a new-feature marker; callouts on pictures are lettered markers with a leader line placed
automatically from the captured items, movable and deletable, each with an entry under the picture; picture views are full window, cropped region and zoomed
focus on the clicked area; the editor also has find and replace across the book, a check tool, and comments on any paragraph.

Parts, in order:
1. **Format version 5, the page model and the text marks (DONE 2026-10-20)**: `src/project/page.ts` (blocks, cleaning, moving), `src/project/text.ts` (marks),
   `src/project/ids.ts`, pages saved as `topics/<id>.json` (`src/project/files.ts`), migration 4 to 5, `docs/format-spec.md` ("The page"). Counts: helper 60,
   app shell 25, TypeScript 149 (147 pass; the 2 old `python3` ones fail on this PC). The panes and editor have no Node tests (they are drawn on a screen) and were tried in the real window.
2. **The three panes and the block editor (DONE 2026-10-20)**: `src/page-editor.ts` (the middle pane), the properties pane and F6 in `src/main.ts`, styles in
   `src/style.css`, written up in `docs/editor.md`. Heading, paragraph, picture, numbered procedure and callout box blocks, each with Move up, Move down and
   Delete, marks buttons, a preview of the marks, announcements. Tried in the real window (see `docs/editor.md`).
3. **Procedures and callout boxes (DONE 2026-10-20, in the same piece)**: steps with an optional picture and result line, and the six kinds of box.
4. **Lettered callouts on pictures (DONE 2026-10-20; Jason chose: made automatically from a click picture's clicked item, and moved with typed numbers first,
   mouse dragging later)**. a. **Format version 6 and the rules**: `Picture.callouts`, `src/project/callouts.ts` (letters, marker placement, entries, leader
   line geometry, the dialog's checks, cleaning, `newCalloutFromClick`, `setCallouts`), 19 tests, `docs/format-spec.md` ("Lettered callouts"). b. **Drawing and
   entries**: `src/picture-marks.ts` draws the click circle and the callouts over a picture (an SVG laid over it, hidden from a screen reader) and lists the
   entries under it; used by the Pictures list thumbnails and by `src/page-editor.ts` (picture blocks and step pictures). c. **The Callouts dialog**
   (`calloutsDialog` in `src/dialogs.ts`, the Callouts button on each picture in `src/main.ts`) and the first callout made automatically when click
   pictures are added (`captureClicks` in `src/main.ts`). Written up in `docs/editor.md` ("Lettered callouts"); tried in the real window (scenarios `callouts`,
   and `circles`, `roundtrip` updated, in the scratch `ui_test.mjs`). Pointing with the mouse was added after (item 5). Not built: drawing callouts and the click
   circle into exported pages (when export is built, reuse `shapesFor` and `circleFor` so the editor and the book always agree); a screen reader pass.
5. **Picture views (DONE 2026-10-20; Jason chose: the zoom size is a project setting, one for the book and one for a quick guide, like the circle)**.
   a. **Format version 7 and the rules**: `Picture.view` (crop region or zoom on the click), `project.zoom {book, guide}`, `src/project/views.ts` (`shownPart` is the one
   place that decides what is shown: exports must reuse it), `setPictureView`, the dialog checks, cleaning, migration 6 to 7, 14 tests, `docs/format-spec.md`
   ("Picture views"). b. **The screens**: `pictureBox` and `entryList(picture, shown)` in `src/picture-marks.ts` draw a picture through its view with the circle and
   callouts laid over it (used by the Pictures list and the page; callouts outside the shown part are not drawn and their entry says so; markers are sized by the
   shown width); `pictureViewDialog` and `zoomSettingsDialog` in `src/dialogs.ts`; the Picture view and Zoom settings buttons and the "Show the pictures as in the"
   preview in `src/main.ts`; a global `[hidden] { display: none !important; }` in `src/style.css` (the keyboard run found the region boxes staying on screen).
   Written up in `docs/editor.md` ("Picture views"); tried in the real window (scenarios `views`, `keyboard2`, and `circles`, `callouts`, `roundtrip` updated).
   c. **Pointing at a picture (DONE 2026-10-20)**. Jason said callouts must be as many as someone needs and that there must be a way for someone to make them
   themselves (there is no limit, tested with 300; Add a callout works on every picture) and chose the mouse control: `src/pointing.ts` (the rules: pointer to picture pixel,
   draw, move, resize by corner or key, key steps, words; 9 tests), `src/pointer-layer.ts` (the handles laid over a sample: mouse drag with pointer capture, Escape to put back,
   focusable outline and marker with arrow-key moves, Control to resize, announcements), used by `calloutsDialog` (one selected callout at a time, picked by focus, Add or
   pressing another marker) and `pictureViewDialog` (the crop region) in `src/dialogs.ts`. The typed boxes stay the exact record and everything pointed at fills them in.
   Written up in `docs/editor.md` ("Pointing at a picture"); tried in the real window (scenario `pointing`, with a real mouse and keys through the browser's input channel).
   Still to do by a person: a screen reader pass over the handles (they use `role="application"` so arrows reach them; the typed boxes are the fallback).
6. **Comments (DONE 2026-10-21)**: format version 8 (`Page.comments`, saved in the topic's page file), `src/project/comments.ts` (rules), `src/project/comment-list.ts` (the
   book's unresolved list, a block in words), `commentsDialog` and `unresolvedDialog` in `src/dialogs.ts`, the Comments button on every block in `src/page-editor.ts` and
   the Unresolved comments button and properties line in `src/main.ts`; 12 tests; `docs/format-spec.md` ("Comments"), `docs/editor.md` ("Comments"); tried in the real
   window (scenarios `comments`, and `keyboard2` extended). Comments are never put in a preview or an export. No replies and no author names (Jason's defaults).
7. **The print and help site previews (DONE 2026-10-21; Step 4's last item)**: `src/render/overlay.ts` (the drawing over a picture as plain data, also written as SVG text; the editor's
   `marksOverlay` now uses it), `src/render/html.ts` (text with marks, figures with callouts and entries, procedures, callout boxes, the notes for the writer, variables filled in,
   everything escaped), `src/render/print.ts` (the book as sheets, contents, chapter openers), `src/render/help.ts` (a help page with tree, breadcrumbs, Previous and Next); 15 tests; the
   three tabs and the preview panel in `src/main.ts` (`setViewMode`, `renderPreview`) and `src/style.css`; written up in `docs/editor.md` ("The print preview and the help site
   preview"); tried in the real window (scenario `previews`). **The exports (Step 6) must reuse `src/render/`** with `notes: false` and `imageSrc` returning file names; the crop
   uses CSS `object-view-box`, which an export for other browsers will need to replace with a cropped picture file. Jason's default: the preview flags pictures too small on paper and does
   not switch them to a crop or zoom by itself (the design says the layout switches; ask him if he wants it automatic). Not built: real page breaks and page numbers (they come with the
   PDF), search, the index and the FAQ of the help site, a quick guide preview.
8. **Step 5, marks and colours (started 2026-10-21; Jason was away and said to keep going down the checklist, so these defaults were chosen and he should confirm them)**.
   a. **Format version 9 and the rules (DONE)**: `Picture.shapes` (arrow, text box, rectangle, numbered marker, in picture pixels, bottom to top), `project.styles` (named colour
   sets), `src/project/contrast.ts` (hex colours, the ten swatches, WCAG 2.2 contrast: text 4.5 to 1, graphics 3 to 1, the average colour behind a mark), `src/project/shapes.ts`
   (new marks, cleaning, arrow head, text wrapping, what a mark says, the checks), `src/project/styles.ts` (apply by copy, names, cleaning), migration 8 to 9, 18 tests,
   `docs/format-spec.md` ("Marks drawn on a picture", "Named styles"). Defaults chosen: applying a style copies colours (no link); a marker's label is typed by the author and its letter
   colour is black or white by contrast; a text box's fill is white; a kept low-contrast choice is recorded when a mark is saved while failing (`keptLowContrast`). b. Drawing the marks in
   the editor, the previews and the exports, and adding them to a picture's description. (DONE) `src/render/overlay.ts` draws marks (`shapeParts`: the arrow's line and head, the rectangle with its
   see-through fill, the text box with its words wrapped into lines, the marker with a letter that is black or white by contrast) between the click circle and the callouts; `altTextFor` adds
   "Marks: ..."; the preview notes mention marks with no alternative text and low contrast. c. The Drawing dialog (DONE): `src/drawing-dialog.ts` (add, typed boxes checked by `checkShapeInput`,
   pointing with the shared pointer layer, which gained extra points, line drawing and pickable outlines; swatch lists, contrast lines in words with symbols, announcements; named styles; save records
   `keptLowContrast`), `src/backdrop.ts` (reads the colour behind a mark through a canvas), the Drawing button and "Drawing: ..." line in `src/main.ts`; written up in `docs/editor.md` ("Drawing
   marks"); tried in the real window (scenarios `drawing`, `keyboard2` extended). Not built: the accessibility check that lists every low-contrast mark and every mark with no alternative text across the
   book (the data is there: `shapeChecks`, `missingAlt`, `keptLowContrast`), a contrast check of the built-in callout box styles in a list, drawing marks into exports (reuse `src/render/overlay.ts`;
   the text box lines are drawn as separate SVG texts, which an export to PDF or Word must keep), a quick guide preview. Defaults for Jason to confirm are in the first paragraph of this item.
9. **The book check and the accessibility check (DONE 2026-10-21, ahead of Steps 6 to 8 because it needed no decisions from Jason; Step 9's first two items)**: format version 10 (`project.checks.ignored`),
   `src/project/checks.ts` (the rules: pictures and marks with no alternative text, colours too close, callouts with no name or sentence, empty topics and blocks, missing files, variables with no
   value or not used, pictures too small for paper; ignore one, ignore all of a kind, bring back, the summary in words, cleaning), `src/check-dialog.ts`, the Check the book button and `goToIssue` in
   `src/main.ts`; the print size rule moved into `src/project/views.ts` (`printScale`, `MIN_PRINT_SCALE`) so the check and the preview share it; 12 tests; `docs/editor.md` ("The book check"),
   `docs/format-spec.md` ("The book check"); tried in the real window (scenarios `check`, `keyboard2` extended). Not checked because the book cannot have them yet: skipped heading levels, links, tables
   with no header row. The export should offer to run this check first, and should never require it.
10. **Exports, the first part of Steps 6 and 8 (DONE 2026-10-21 while Jason was away; the parts that needed no decision)**: `src/render/flatten.ts` (a picture cut to the part shown with its marks drawn in,
    as a PNG, on a canvas), `src/export/pictures.ts` (the flat pictures for a book), `src/export/json.ts` (JSON with images, and reading it back), `src/export/markdown.ts`, `src/export/help-site.ts` and
    `site-assets.ts` (the help site with search), `src/export-dialog.ts`, and the Export and Import an export buttons and `exportBook` and `importExport` in `src/main.ts`; `docs/exports.md`; 10 tests in
    `tests/export.test.ts`; tried in the real window (scenario `exports`, with pixel checks of the drawn pictures, the search script run for real and an import round trip; `keyboard2` extended). Each export is saved as
    one zip through the native Save dialog, which no test can drive: Jason should try Export and Import an export by hand. Not built: the book PDF, the short guides, the automatic crop or zoom for
    pictures that would print too small (the to-do list asks for it in Step 6; the preview only flags them), the book index and the collapsible FAQ of the help site, an installer.
11. **Word export (DONE 2026-10-21 while Jason was away)**: `src/export/docx.ts` (a `.docx` with real styles, a table of contents field, numbered steps that restart for each procedure, inline pictures with
    alternative text, callout box styles, header and page number; see `docs/exports.md`), "Word" in `src/export-dialog.ts`, and `exportBook` in `src/main.ts` (saves one `.docx`, `chooseExportPath` takes the extension).
    Two tests in `tests/export.test.ts`; scenario `word` in the real window plus a check that the real Word opens it, updates its contents and saves a PDF. Jason should try Export, Word by hand through the Save dialog.
12. **Short guides, the model, the dialog and the preview (DONE 2026-10-21 while Jason was away; Step 6's first two items except export)**: format v11 (`project.guides`, commit e952bb2), `src/project/guides.ts`
    (rules), `src/render/guide.ts` (the guide as HTML; shares `figureHtml` with the book, which gained `FigureOptions`: step number, description fallback, close-up), the step-number marker in
    `src/render/overlay.ts` (`overlayFor` takes a step number), `src/guides-dialog.ts`, the Guides button and the Guide preview tab in `src/main.ts`; tests in `tests/guides.test.ts` and `tests/guide-render.test.ts`;
    tried in the real window (scenario `guides`; `keyboard2` extended). Choices made without asking, for Jason to confirm: a guide is made of topics with numbered steps and takes only their steps and boxed notes
    (the book's paragraphs, headings and loose pictures stay out); each step is headed "Step N" (numbered again for each list); the step number marker is dark blue (not red, so it is not mistaken for a lettered
    callout); close-ups are on by default and shown for whole pictures that have a click; the left layout shows two pictures (whole and close-up) because a step holds one picture. Not built: exporting a guide as a help site,
    the third picture of the left layout, check rules for guides.
13. **A guide as Word (DONE 2026-10-21 while Jason was away)**: `src/export/guide-docx.ts` (shares the book's styles through `assembleDocx` in `src/export/docx.ts`), `flattenGuide` and `guideKey` in
    `src/export/pictures.ts` (a picture for each step, since it carries the step's number, and a close-up), "Guide (Word)" in the Export dialog (with a guide picker, switched off when there are no guides) and
    `exportBook` in `src/main.ts`; 3 tests in `tests/guide-export.test.ts`; tried in the real window (scenario `word` extended) and in the real Word (see `docs/exports.md`). Jason should try Export, Guide (Word) by
    hand through the Save dialog.
14. **PDF (DONE 2026-10-21; Jason said yes to Rust in the shell)**: `src-tauri/src/pdf.rs` (three commands; WebView2 `Page.printToPDF` in a hidden window; one at a time; refusals; 180 s limit), `src/export/pdf.ts`
    (the page, `anchorPages`, page numbers), `pdf-css.ts`, `pdf-make.ts` (prints twice to settle the contents), `pdf-job.ts` (the shell and the work folder), "PDF" and "Guide (PDF)" in the Export dialog and
    `exportBook` in `src/main.ts`, a capability scope for `$TEMP/openexplainer-pdf` in `src-tauri/capabilities/default.json`; `renderPrintPreview` takes the contents' page numbers; 6 tests in `tests/pdf.test.ts`,
    1 Rust test; tried in the real window (scenario `pdf`). `CLAUDE.md` and `NOTICE` were updated. Jason should try Export, PDF and Guide (PDF) by hand through the Save dialog, and open a PDF in a desktop PDF reader or another
    reader. Not done: a screen reader or desktop accessibility check of the PDF, a guide as a help site.
15. **Automatic zoom for print (DONE 2026-10-21; Jason: a setting that starts off)**: format v12 `project.paper.autoZoom` (off), `switchedForPaper` / `forPaper` in `src/project/views.ts`, `RenderContext.paper`,
    `flattenPlaced(..., { paper })`, Word captions and the book check follow it, a box in Zoom settings, a note for the writer in the print preview; tests in `tests/paper.test.ts`; scenario `paper`. Applies to the print
    preview, PDF and Word only.
16. **The book index (DONE 2026-10-21; Jason: the software writes the first pass, the author edits it and can update it)**: format v13 (`TreeNode.index`, commit dad1f7a), `src/project/book-index.ts` (the first pass from the
    book, editing as lines, update, the index of the book), `src/render/index-html.ts`, the terms box and Suggest terms in the Properties pane and the Index dialog (`src/index-dialog.ts`) in `src/main.ts`, and the index in the
    print preview, PDF (page numbers), Word, help site and Markdown; tests in `tests/book-index.test.ts` and `book-index-output.test.ts`; tried in the real window (scenario `index`; `word` and `pdf` extended) and in the real Word.
    Not built: the AI's first pass of index terms (Step 7 says it may draft them; the software's own first pass works without), sub-entries ("Save, as a copy") and "see also", index terms on a picture or a
    paragraph (terms are per topic), a book check rule for topics with no terms.
17. **The MCP server (DONE 2026-10-21; Jason chose the app with no window, safe defaults, MCP first)**: `openexplainer.exe --mcp` (`src-tauri/src/mcp.rs`, `mcp.html`, `src/mcp/`: `protocol.ts`, `paths.ts`, `session.ts`, `blocks.ts`,
    `tools.ts`, `capture-tools.ts`, `log.ts`, `connect.ts`, `main.ts`), `src/export/make.ts` (the export maker the Export dialog and MCP share), the **MCP access** dialog (`src/mcp-dialog.ts`, off by default, a folder, whole
    screens off by default, the lines to connect an assistant), a plain log, `Test MCP.bat` (`tools/mcp-e2e.mjs`). Tested: unit tests (`tests/mcp*.test.ts`), the end-to-end test against the real app, the capture
    tools with made-up windows and real injected clicks (scratch `mcp_capture_e2e.mjs`), and the dialog in the real window (scenario `mcp`). See `docs/mcp.md`. Not done: a real assistant connecting
    to it (Jason should try: MCP access, copy the lines, ask the assistant to document something), the check that an assistant's own click-through of a real program works (the tests used made-up windows). Tried in a **release** build with its pages inside it
    (`cargo build --release --features tauri/custom-protocol`; a plain `cargo build --release` still loads its pages from the dev server): `--mcp` works there too (a release program is a GUI program and still gets the pipes).
    `OPENEXPLAINER_EXE=<path> node tools/mcp-e2e.mjs` tries one (it saves and restores the real MCP settings).
18. The **local AI** (Step 7), plan and licence check in `docs/local-ai-plan.md`. Jason confirmed on 2026-10-21: Unsloth's `Qwen3.5-4B-Q4_K_M.gguf` (2,740,937,888 bytes, pinned by commit and SHA-256; Apache 2.0 all the way down),
    the runtime (llama.cpp `llama-server`, MIT) inside the installer, the model downloading the first time the built-in model is turned on, drafts and writing-style notes stored in the project (format v14, part 4).
    **Part 2 DONE 2026-10-21, tried against a stand-in download site only** (the model download: `src/ai/download.ts`, `src/ai/shell-files.ts`, `src-tauri/src/models.rs`, the download controls in `src/ai-dialog.ts`, tests `ai-download.test.ts` with `fake-hub.ts`, scenario `aidownload`; see `docs/local-ai-plan.md`). **Part 1 DONE 2026-10-21** (settings and the connector, no download): `src/ai/` (`settings.ts`, `model-info.ts`, `types.ts`, `local.ts`, `connector.ts`, `model-state.ts`), `src/ai-dialog.ts` (the **AI help** button),
    `src-tauri/src/ai.rs` + `config.rs`, `tests/ai.test.ts` + `tests/fake-llama.ts`, scenario `ai`. **The first real 2.7 GB download was done 2026-10-21 at Jason's yes** (about 50 s, checked, matches the pinned fingerprint; Resume from 5 MB short also tried against the real site; details in `docs/local-ai-plan.md`). The model is in `%LOCALAPPDATA%\org.openexplainer.app\models`. **Part 3 DONE 2026-10-21** (the runtime, tried with the real model): `Get AI Runtime.bat` + `tools/get-ai-runtime.mjs` + `tools/ai-runtime.json` (llama.cpp b11803 pinned), `src-tauri/runtime/llama` (not in git; bundled by `bundle.resources`), `src-tauri/src/llama.rs`, `src/ai/runtime.ts`, `src/ai/app.ts`, the **Test the AI** button, a `connect-src` for the page's security policy (the part 2 download would have been refused in a release build without it), NOTICE for llama.cpp; scenarios `aitest` and `aikill`; release build tried. **To run a fresh checkout's AI: double-click `Get AI Runtime.bat` once, then `Run OpenExplainer.bat`.** **Part 4 DONE 2026-10-21** (Jason confirmed its five points): draft callout sentences with the review list, format v14 (`project.json` `writingStyle` + `drafts.json`). `src/project/drafts.ts`, `src/ai/drafting.ts`, `src/drafts-dialog.ts`, `src/drafting-ui.ts`, `src/style-dialog.ts`, buttons in `src/main.ts` (AI drafts (n waiting), Writing style, Draft callout text on a picture and for a topic), the book check note, tests `drafts` and `drafting`, scenarios `drafts` and `draftreal`; see `docs/local-ai-plan.md` "What part 4 is" and `docs/format-spec.md`. CURRENT_VERSION is 14 (the `roundtrip` scenario hard-codes it). **Part 5 DONE 2026-10-22** (Jason confirmed its five points): **Draft a procedure from the clicks**, steps written by rules from the click notes (no AI; a real-model try showed it adds little and invents typing), kept in the list now named **Drafts**, Accept adds a numbered procedure to the end of the page; format v15. `src/project/procedure-draft.ts`, `src/project/click-item.ts`, `src/project/drafts.ts` (two kinds), `src/drafts-dialog.ts`, the button in `src/main.ts`; tests `procedure-draft`, scenarios `procedure` and `procedurereal`; see `docs/local-ai-plan.md` "What part 5 is". **Also fixed: an older project with page text could not be opened by a newer program** (see the same section). **Part 6 confirmed by Jason 2026-10-22 (all five defaults); built as three steps, each committed on its own.** **6a DONE 2026-10-22**: **Draft an opener for this chapter** and **Draft a chapter summary here** (buttons above the page editor), format v16 (`chapter-text` and `box` draft kinds, `project.json` `avoidWords`), `src/ai/chapter-text.ts`, `src/project/page-text.ts`, `src/project/avoid-words.ts`, `src/drafting-ui.ts` (`draftChapterTextFor`), the entries in `src/drafts-dialog.ts`; tests `chapter-text` and `drafts16`, scenarios `chapters` and `chapterreal`; real sentences in `docs/local-ai-plan.md` "What part 6a is". CURRENT_VERSION is 16. **6b DONE 2026-10-22**: **Suggest boxed notes for this topic** (button above the page editor), `src/ai/boxes.ts` (JSON answer through a new `jsonSchema` option on the question, evidence checked word for word, a Caution rule, an unbacked Caution starts as a Design Tip, the author chooses the kind), `draftBoxesFor` in `src/drafting-ui.ts`, `boxWaiting` in `src/project/drafts.ts`; test `boxes`, scenarios `chapters` (refusals) and `boxesreal`; real sentences in `docs/local-ai-plan.md` "What part 6b is". **6c DONE 2026-10-22** (Part 6 is complete): `src/project/consistency.ts` (three rules: control name differs from the captured name, step verb does not suit the control, word on the Words to avoid list), `src/project/avoid-words.ts` (`avoidCountWords`), three new book check notes in `src/project/checks.ts`, the Words to avoid box in `src/style-dialog.ts` (now takes and returns `{ style, avoid }`), `goToIssue` in `src/main.ts`; test `consistency`, scenario `consistency`; see `docs/local-ai-plan.md` "What part 6c is". **Real-mouse scenarios (roundtrip, saveopen, circles, pointing) could not be verified on 2026-10-22: they failed because the recorded click positions were off from where the test put the cursor, which points to someone using the mouse during the runs; they need a rerun when the PC is idle (see the memory note real-window-tests-need-idle-mouse).** Next: The model reading pictures (the `mmproj` file, point 5 of the part 5 plan) is still undecided; then part 7 (own keys) and part 8 (the MCP draft tool).

## Step 10, documenting OpenStage Author (2026-10-24 and 2026-10-28)

The OpenStage Author User Guide and its Quick Start were first made on 2026-10-24 through the MCP tools (see `docs/mcp.md`). On 2026-10-28, at Jason's yes to all three, Step 10 went further. Everything below is drafted, not reviewed by a person.

- **Structure.** The guide moved from 18 chapters to the 15 chapters and an appendix of the how-to book template, with `move_topic` (no content was rewritten, ids and pictures stayed). The chapter list is `HOW_TO_BOOK_CHAPTERS` in `src/project/model.ts`, and a new project made from the OpenStage how-to book template now has those 16 chapters (it had three). The chapter titles are my reading of the guide's feature areas, not Jason's: he should confirm or change them. The guide's own `project.json` still says `template: empty` (nothing reads it after a project is made).
- **Tools added for assistants** (all in `src/mcp/tools.ts`, tested in `tests/mcp.test.ts`): `move_topic`, `import_picture` (a PNG or JPEG from the MCP folder, as Import does), `add_callout` and `delete_callout` (callouts on a window, region or brought-in picture, which have no click to make one from), and a `template` choice for `create_project`. These answer three of the faults the manuals found (no callouts on window pictures, no way to bring a picture in, no way to start from the template).
- **Callouts.** 11 window pictures of the guide now have lettered callouts (the tour of the window has seven). Two overview pictures were cropped so they print larger.
- **Print.** A chapter named Appendix opens as "Appendix" and "In This Appendix" in the print layout and PDF, not "Chapter 16" (`src/render/print.ts`). The contents and the topic numbers still count it as chapter 16.
- **Short guides**: four tasks (a Quick Start for a first lesson, add narration, make a quiz, bring in slides and a recording), each in both layouts, as PDFs in `Short guides` beside the book.
- **Not done**: the click capture still sometimes names a button "text", "group" or "window" in Chromium and Tauri windows (about half the time in some programs). It needs runs with the real mouse on an idle PC to find out why; nothing was changed. A person still has to read the whole guide. The tour-of-the-window picture still prints at about half size, which the book check notes; it is a whole-window overview on purpose.

## The improve-build list (2026-11-01): items 2 to 10, then 1

From Jason's feature list (a Docs file of his). Jason asked for items 2 to 10 and then 1, with every design choice left to the AI assistant and listed, and said to push to main when done (no tags, no releases; the v0.1.0 and v0.1.1 drafts stay unpublished). Each item has tests, docs and its own commit; the full suite is 541 tests and the only two that fail on this PC are the two that need Python (`the packed file is a valid zip...` and `compressed zips from other programs can be read`). The project format went from 16 to 21.

| Item | Commit | Format | Where |
| --- | --- | --- | --- |
| 2. Links between topics, See also, broken-link check | 0211d9e | 17 | `src/project/links.ts`, `src/links-dialog.ts`, `src/render/see-also.ts` |
| 3. Look of the outputs: fonts, accent, logo, title page, header and footer, paper | 2acc91a | 18 | `src/project/look.ts`, `src/look-dialog.ts` |
| 4. Snippets, conditions and targets | 5a38ad6 | 19 | `src/project/snippets.ts`, `src/reuse-dialog.ts` |
| 5. Import from Word | d222c8d | none | `src/import/` (`xml.ts`, `docx.ts`, `apply.ts`) |
| 6. Snapshots, and a Word review copy with comments that come back | 02ca982 | 20 | `src/project/history.ts`, `snapshots.ts`, `src/history-dialog.ts`, `src/import/review.ts`, `src/export/docx.ts` (review) |
| 7. EPUB 3 | 0f2fe6e | none | `src/export/epub.ts` |
| 8. Markdown pages and llms.txt in the help site | 9968875 | none | `src/export/help-site.ts`, `markdown.ts` (`topicPageMarkdown`) |
| 9. A bigger book check | e4a21e6 | none | `src/project/book-checks.ts` |
| 10. Translation round trip (XLIFF), and the language of the book | e61aaba | 21 | `src/translate/`, `src/project/language.ts`, `replace-picture.ts` |
| 1. Screen reader pass: machine checks and a script for a person | (see git log) | none | `tools/a11y/`, `docs/screen-reader-*.md` |

Choices made without asking (all written in the docs named): links show their words plus the topic's number, and in a PDF its page (Word: words and number; help site: plain link). A snapshot holds the same files a saved project is made of, so an old one is upgraded when read; the author's own snapshots are never dropped for room (20 at most). The review copy bookmarks every block and topic heading so a reviewer's Word comments find their place; the copy sends only comments and brings back only comments. A translated book is a **copy** (a new project file), never an edit of the open book, because translating in place would lose the original; the language field (format 21) was added because a French book that says it is English is read badly by a screen reader. Word import marks everything Drafted and removes typed heading numbers. XLIFF is version 1.2 only.

**Tried in the real program** (a built `openexplainer.exe` driven through the page's debugging port, on a copy of the OpenStage Author guide): Export's new kinds and language box, Look's language box, History (take, compare, restore with a safety snapshot, delete), the Replace the picture file button (34 checks); every window the toolbar opens and eight a topic's page opens (216 accessibility checks); the guide exported as help site, e-book, PDF, Word, review copy and XLIFF through the assistant tools and read back (Word round trip: 16 chapters, 92 nodes, 45 pictures; a pretend French translation of all 1164 pieces in 28 ms; the e-book's 298 links all resolve).

**Not tried** (say so; do not claim it): the operating system's file choosers behind Import from Word, Bring in review comments, Import a translation and Replace the picture file (the page cannot drive them; their work is tested without a screen and their buttons are checked); a real reviewer's comments made in real Word (the tests inject them); a real translation program (OmegaT or another) reading and writing the XLIFF; the e-book in EPUBCheck or a reading app; the Word file opened in Word; the PDF in a desktop PDF accessibility checker; **a person with NVDA** (item 1: the script is `docs/screen-reader-pass.md`, a ready-to-use copy is in Jason's Documents folder "Screen reader pass", and the machine results are `docs/screen-reader-machine-checks.md`; the results of a person's pass go in `docs/screen-reader-results.md`, which says "not yet done").

**Faults the machine checks found and fixed:** every picture in the PDF had a second, outer figure tag with no alternative text (now a group); the help site's skip link did not always move the keyboard into the topic (now the topic area can take focus).

**The OpenStage Author guide was linked on 2026-11-01** (Jason's yes): its 33 typed references ("Chapter 14", "topic 6.1") became real links to those topics, after a snapshot called "Before real links, 2026-11-01" was taken inside the project and a copy of the old project and its five exports was kept in `Before real links (2026-11-01)` beside them. Fourteen of the links replaced bold "Chapter N" words in topic 1.3. The guide's PDF, Word file, help site, JSON and Markdown were made again (the PDF now has 328 link tags, was 295). Linked words that already say the number ("Chapter 4") are not followed by it again (`wordsSayNumber`, `tests/link-numbers.test.ts`). The Quick Start and the short guides were not changed (a guide never has links) and the documentation zip in Documents was made again the same day with the linked guide, the short guides and these documents (the old zip is kept beside it as "OpenExplainer documentation (previous, 2026-10-27).zip").

**The OpenExplainer User Guide was updated on 2026-11-01** (Jason's yes), through the assistant tools, in \`Documents\\OpenExplainer Manual\`: eight new topics at the ends of chapters 2, 3, 6 and 7 (2.5 Snapshots, 3.8 Links and See also, 3.9 Snippets, conditions and targets, 3.10 Bringing in a Word manual, 6.3 Sending the book out for review, 7.8 The look of your book, 7.9 An e-book, 7.10 Translating your book), changes to 13 old topics (1.1, 1.3, 2.4, 3.2, 3.7, 6.1, 7.3, 7.4, 7.5, 9.3, 10.1, 10.2, 10.3) and 11 glossary terms, six pictures of the new windows taken from a copy of the program with lettered callouts (the Look and Reuse windows are taller than the screen's window, so they show the part the text talks about), and 71 typed references turned into links. VERSION is now 0.1.1, new topics carry a New in this version box ("Added after version 0.1.1"), every new topic is Drafted, and the guide holds a snapshot "Before the update of 2026-11-01". The old files are in \`Before the 2026-11-01 update\`; the guide's MCP log has the update appended. Not done: the older pictures still show the older toolbar, the Quick Start is unchanged, and the documentation zip (made that morning) still holds the older guide and its read-me says so.

**The OpenExplainer User Guide was revised again on 2026-11-01 after another reviewer's audit** (three files in Jason's Downloads: `audit.md`, `blueprint.md`, `topic_table.md`; Jason said "go ahead and make the changes", Quick Start included), through the assistant tools. Every topic was rewritten from a script (result lines 103 to 65, every procedure has a bold lead-in, 21 topics renamed to task headings, Cautions 22 to 11 and boxes beside the procedure they bear on, sentences split, 8 pictures merged into others and 35 cropped, the eight "New in this version" boxes removed, writing style and 21 words to avoid set, the index rebuilt to 209 entries). Decisions to remember: VERSION is **0.2.0** (Jason's decision in the blueprint; the program and installer are still 0.1.1, so topics 1.5 and 2.1 are marked Needs recheck); there is no front-matter page type, so the version and licence page and the conventions page are topics 1.4 and 1.5; merged pictures stay on the step whose click they show, because a guide takes only step pictures; GUIDE_DATE is a new variable. The Quick Start gained topic 2.4 (saving): 8 tasks, 11 pages (was 18). The PDF went from 97 to 90 pages. Four pictures were not taken (4.2 overlay, 4.3 Stop window, 4.4 Review your clicks, 6.3 Bring in review comments) because they need the real capture helper; those topics are marked Needs recheck. Old files: `Documents\\OpenExplainer Manual\\Before the editor's review (2026-11-01)`, plus a snapshot inside the project. The full list, with where the blueprint was not followed, is in `Review changes and what is left (2026-11-01).md` beside the guide. The documentation zip in Documents was made again that afternoon (Jason's yes) with the revised guide, its e-book, the review notes and this file; its read-me is rewritten, the backup folders are left out, and the morning zip is kept beside it as `OpenExplainer documentation (previous, 2026-11-01 morning).zip` (the 2026-10-27 one is still there as well). Not done: the four pictures, a person's read-through, the installer and version question, and pushing the commits.

**The four missing pictures of the OpenExplainer User Guide were taken later on 2026-11-01** (Jason: "Go now, hands off"): 4.2 (Select on the screen, partway through a drag), 4.3 (the Stop window), 4.4 (Review your clicks) and 6.3 (Bring in review comments), each on its step with lettered callouts and the step words naming the letters; the four topics are Drafted again, the book check says nothing to fix, the PDF is 93 pages and every export was made again. How, and what to know: they are pictures of my own copy of the program driven through its debugging port; a plain full-screen "desk" window with the made-up Acme Draw program on it covered the main screen, so the overlay snapshot and the click pictures show nothing private; real clicks were used only for 4.4 and only when nobody had used the mouse for several seconds (each click is checked: the pointer must still be on target and the window under it must be Acme Draw). Windows keeps the Stop window out of every screen copy (`content_protected` in `src-tauri/src/capture/clicks.rs`), so its picture is the window's own page drawn by the program at twice the size, without the title bar, brought in with `import_picture`. 6.3's file chooser was filled in through Windows' own Open box (messages sent to its file name box and its Open button): Tauri locks `window.__TAURI_INTERNALS__.invoke`, so a page cannot be told a file name instead. 4.3 now uses the button's real name, Stop and keep the clicks (it said Stop). A snapshot "Before the four pictures of 2026-11-01" is inside the guide, and a copy of the file from before and the picture files are in `Documents\\OpenExplainer Manual\\Four pictures (2026-11-01)`. The scripts were not saved. Jason then asked for the Quick Start to be updated: it now also takes topics 4.3 and 4.4 (the click-by-click capture and its review), which is the main way to document a task and is the part of the program the new pictures show; 10 tasks, 46 steps, 15 pages (was 8 tasks, 11 pages), and the Quick Start as it was is kept in the "Four pictures (2026-11-01)" folder. The documentation zip in Documents was made again afterwards (Jason's yes), with the guide that has these pictures and that Quick Start; it replaced the zip made earlier that afternoon (the morning one and the 2026-10-27 one are still beside it).

**Two new product manuals and an Author update were made on the night of 2026-11-01** (Jason: "it's time to create manuals for OpenStage-Assess, OpenStage-Recorder, and update OpenStage-Author", also PDF Remediator; he left the PC on). Answers he gave: everything is OpenStage except PDF Remediator; Assess and Recorder are the installed copies on his Desktop; no log-in is needed; GitHub (private and public) is for documentation; keep the PC awake; he would stop me only for something that costs money or cannot be undone; nothing pushed or released. **OpenStage Assess** (`Documents\OpenStage Assess Manual`): 10 chapters, 49 topics, 58 pages, 19 window pictures, a 7-task Quick Start; made from the installed OpenAssess 0.1.0 run in a demo folder (`OPENASSESS_HOME=C:\Users\Public\Documents\OpenAssess`), the program's UI source and its README and TESTING-TODO. The program still calls itself OpenAssess. **OpenStage Recorder** (`Documents\OpenStage Recorder Manual`): 7 chapters, 32 topics, 40 pages, 13 pictures, a 6-task Quick Start; a real recording of the plain demo desk with no microphone, sound or webcam (a Practice take cannot be edited); the installed build is older than the source (no Quick record, hiding windows, pointer noting, suggested zooms). **OpenStage Author guide** updated from the repository's documents (6 new topics, 5 changed), all marked Needs recheck and without pictures, because the installed Author (30 October) is older than the features (31 October and 1 November, in the private pre-release v0.1.0-alpha.2, which I did not download or install: that needs Jason's yes). **PDF Remediator** was NOT touched: its final program was still being built (installer 0.3.0 in `%USERPROFILE%\PDF Remediator - final`, source in `%USERPROFILE%\PDFRemediator` on branch dev/desktop-retry-update). Methods that worked and traps are in the memory note "night-manuals-2026-11-01". Each new folder has a notes file ("What the ... manual found.md" and "What changed in the OpenStage Author guide (2026-11-01).md"). The documentation zip in Documents was made again with all of it.

**Later that night (2026-11-01), the Author guide was checked against alpha.2 and the PDF Remediator guide was updated.** Jason said yes to downloading and installing OpenStage Author `v0.1.0-alpha.2` (60.4 MB, SHA-256 `4024afe7...1640e38`, matched the release page); it was installed over the 30 October build for his own account and the Desktop shortcut starts it (the installer is in Downloads). The new pickers, inputs, four games, Publish window (three packages, Word copy, MP4), Translate and MCP access were read in the running program and have new pictures; eight of the eleven changed topics are Drafted; **6.7, 7.4 and 13.4 stay Needs recheck** (they need a picture file chosen in Windows' Open window; the test seam `window.__openstageTestPick` exists for that). **PDF Remediator** (`Documents\PDF Remediator Manual`) was updated from the installed internal Windows trial 0.3.0 (`%LOCALAPPDATA%\PDFRemediator\Trial-1`, `PDF Remediator Setup.exe` on his Desktop): version variable, 1.2, 2.1 to 2.4, 7.3, 8.3, 8.4 (renamed Optional repairs; the CIDSet and letter dictionary choices with their explanation windows), 9.1 and 9.2 and 10.2 and 10.3 (the trial's Python is `runtime\python\python.exe` and needs `--config local-runtime.toml`), and an AI caution in Chapter 6 (the trial has no AI; those topics are Needs recheck). Pictures are the page's own pictures taken through Edge's debugging port, because the window capture came out dimmed. A made-up one-page PDF (`C:\Users\Public\Documents\PDF Remediator Demo\Sample handout.pdf`) was processed in a separate demo workspace (`...\PDF Remediator Demo\workspace`, started with a scratch launcher that calls `pdf_remediator.launcher.launch` with that folder), so his own `output\review-app` was not changed. The setup program was not run. Pictures of Chapters 3 to 7 are still from the earlier build. Each product has a "What changed ... (2026-11-01).md" note.

**A manual for OpenStage Capture Express 0.1.0 was made on 2026-11-03** (Jason: "I need one more document", with the repo `jasonswrench-beep/openstage-capture-express` and the installed program from his Desktop shortcut, `AppData\Local\Programs\OpenStage Capture Express`). It is in `Documents\OpenStage Capture Express Manual`: 9 chapters, 47 topics, 62 pages, 25 pictures, an index, a Quick Start of 3 tasks (4 pages), all exports, and the notes file "What the OpenStage Capture Express manual found.md" (what was not tried and twelve things to look at in the program). Five topics (3.4, 7.5, 7.6, 7.7, 8.3) are Needs recheck (drawing an area, changing a hotkey, the sounds, the Advanced settings and a screen reader were never tried). How it was made, and traps: the program marks its own windows `WDA_EXCLUDEFROMCAPTURE`, so a screen copy of it is empty; the pictures are the program's own drawings of its screens (`--screen <name> --theme light --screenshot file.png --close-after 12`, also `--height`, `--scroll`, `--with-marks`, `--choose-steps`, `--delete-steps`, `--ask-to-empty`), with its made-up example guide and made-up window list. `--screen trash` always draws an empty Trash. Jason's own copy (open since 6:42 that morning) holds the hotkeys, so my copies said they were used by another program. My copies ran with `APPDATA` pointed at a scratch folder and `EXPRESS_GUIDES_FOLDER` and the exports folder at `C:\Users\Public\Documents\Express Demo`, so his settings and guides were not touched. The program's window tree is readable through Windows UI Automation (egui with AccessKit), and I drove it that way, with no mouse, to open the example guide, export all nine formats (1 warning, text never shown), save a copy as one file, open it, delete a guide, see the Trash and restore it, and look at the capture bar's three choices and Cancel. The control places for the lettered callouts were read the same way, with the process made DPI aware and the client area worked out from the window handle (the numbers matched the pictures to the pixel). `import_picture`, `add_callout` and `set_picture_view` did the rest; a picture 1280 pixels wide prints at 49 percent, so each was cropped to 1140 or less (the area screen and the editor were split in two pictures). The Quick Start has 3 tasks because a topic with several procedures restarts its step numbers in the Quick Start. The scripts were not saved. **Real captures were then made (Jason: "Yes, when away")**, by a script that waits until the PC has been idle (`GetLastInputInfo`, desktop not locked) and stops if the pointer is moved by someone: whole screen behind a plain topmost WPF "Acme Draw" desk (WinForms controls show as Pane in UI Automation, so use WPF), and one window (a data: URL form in Chrome with `--user-data-dir`, `--disable-sync`, `--force-renderer-accessibility`). Real clicks and typing by `SendInput`, the bar by UIA, the hotkeys by key presses (only when no other Express copy runs). Worked as written: bar states and messages, pause (a click while paused makes no step), capture now, the three hotkeys, Finish, export, window pictures exactly the window's size. Not as promised: typed text is read only when typing ends with a one-second pause (Tab gave `Type in "Name"` with no text or no step, Enter no step); typing 3.5 s after the click was named after the wrong control; a password box still makes a step (`Type in "Password"`, no text, nothing in any file). The guide says so (3.6) and the notes file lists it for the author. **Mistake and trap:** a fresh Microsoft Edge profile signed itself in to Jason's Microsoft account and showed a sync box with his email address in four test pictures; I deleted those pictures, exports and the scratch profile at once and disclosed it to him in the notes and in chat; use Chrome, and look at every captured picture before leaving it in a public folder. Five topics stay Needs recheck (3.4, 7.5, 7.6, 7.7, 8.3); the book has 25 pictures. Nothing was pushed (the repos are public now). The documentation zip in Documents was made again with this manual.

**A manual for OpenStage Guide (the Microsoft Word add-in) was made on 2026-11-09** (Jason: "write the quick start ... and then the full OpenStage Guide"). It is in `Documents\OpenStage Guide Manual`: a User Guide (104 pages, 14 chapters, 69 topics, 65 pictures, index and links), a Quick Start (14 pages, 8 tasks), the book as e-book, help site, JSON and Markdown, the project, and the notes file "What the OpenStage Guide manual found.md" (what was not tried and twelve things to look at in the product). That product's repository is private and its working copy is not the GitHub main, so none of its details are written here: read the notes file. How it was made: the add-in's own AI assistant session (the sender of `cross-session-message`s, found with `ListAgents`) sent the facts and the pictures, because it has the only working test Word. It would not write the documents itself. The rules it set were followed: do not edit its worktree, do not open or drive Jason's Word, do not restart its local server, push or publish nothing without Jason's yes, and use no wording the author has not chosen. Pictures came as PNG files with alt text and the rectangles of the controls (`pictures.json`, in each picture's own pixels); `import_picture` (the file has to be inside the MCP folder, a subfolder is fine), `set_picture_view` (a region, because the product's pane pictures carry wording left out of the book) and `add_callout` placed them. Traps: a callout's lettered badge sits on the top edge of its rectangle, so in a dense picture it covers the text next to it (use few callouts and shift the tops to clear text); a 1250 pixel ribbon is cut into a left and a right picture so it prints readable; the Quick Start layout "left" puts pictures beside the steps and shrinks wide pictures, so document pictures there are picture blocks after the procedure, not step pictures; `import_picture` answers "as picture ID (WxH)" (not "Its id is"); a run of `pdf_to_png.ps1` (Windows.Data.Pdf) has to be started from the PowerShell tool, not from Bash. Twelve topics are Needs recheck (adding it to Word, the narration script, Send to OpenStage Author, changing an item, Save as PDF, backup and restore, the missing tab). After the book was made the add-in's session checked the text against its source and sent a list of wrong and incomplete claims by topic number; all were corrected (ask for such a fact-check before the final export next time). Nothing was pushed, and the documentation zip was not remade.

**Releases (2026-11-04 and 2026-11-05).** The repository has been public since 2026-11-03, so every push and release is seen by everyone: ask Jason first. His standing release rule is in the memory note `release-step-standing-instruction.md` (after a checked Windows installer: push the commit, a pre-release `vX.Y.Z-alpha.N` with `gh` at `%USERPROFILE%\Tools\github-cli\bin\gh.exe`, only the setup file and its `.sha256.txt`, notes with the full SHA-256 and the commit, then download it back with no sign-in and check the hash, the tag and the visibility). Two releases were made:
- **v0.1.1** (the old draft from 2026-10-27, built from commit 0e3d66f, with the two old guide PDFs) was published as a pre-release on 2026-11-04 at Jason's yes (`gh release edit v0.1.1 --draft=false --prerelease --verify-tag`). An anonymous download matched GitHub's digest (a0487c57...).
- **v0.2.0-alpha.1** was published on 2026-11-05 at Jason's yes: https://github.com/jasonswrench-beep/OpenExplainer/releases/tag/v0.2.0-alpha.1. The version was raised to 0.2.0 in nine files (commit bcbc823, the tagged one, in main's history through the merge commit 03e5427 that also took in a README-only commit from GitHub, a roadmap link). The tag push ran "Build installer" (run 41947059985, success); its release job (changed in that commit) made a draft with only `OpenExplainer_0.2.0_x64-setup.exe` (SHA-256 `ec29b44ed91ea831400edd6b3be07b053d8c73deefc86885e15be2edd0ea30d7`) and its `.sha256.txt`, titled "OpenExplainer 0.2.0 alpha 1", from `docs/release-notes-0.2.0-alpha.1.md`. The notes were then completed by hand with the hash, the commit and what was checked. Before publishing: 541 of 543 TypeScript tests (the 2 old `python3` ones fail on this PC), Rust 66 and 39 with `--locked`, the licence check; the downloaded installer's hash, version (0.2.0) and icon; a silent install over Jason's 0.1.1 (it is now 0.2.0 on his PC); `tools/release-smoke.mjs` (all passed except "AI help sees the downloaded model", because the 2.7 GB model is not on this PC, so Test the AI was not run) and `tools/mcp-e2e.mjs` against the installed program (all passed, 56 tools). Not tried: a person running the installer by hand, AI help with the installed program, NVDA, the OS file choosers, real Word comments, ARM, display scaling.
- **The tag lesson:** a push of `main` was rejected (GitHub's main had one commit I did not have) but the tag push still went through and started the build. The fix was to merge, not rebase, so the tagged commit stayed in main's history. Next time push `main` first and the tag only after it succeeds.
- The workflow's release job now attaches only the setup file and the hash file (no guide PDFs: those in `docs/user-guide` are the 2026-10-23 ones and do not describe 0.2.0). A tag `vX.Y.Z-alpha.N` takes its notes from `docs/release-notes-X.Y.Z-alpha.N.md`. `v0.1.0` is still a draft. The installer is unsigned.

## The OpenStage suite's look (2026-11-11)

Jason, 2026-11-11: "Start in on the new look for Open Explainer", then "keep working until you have finished with the
OpenStage-Explainer (capture). Just keep using the same basic theme for the suite of products." So OpenExplainer is the product the suite's
plan called OpenCapture (its icon says so: "OpenCapture, Open Frame icon"), and it now has the look OpenStage Author and OpenStage Recorder
were given on 2026-11-10 (the design specification and the decisions are in OpenStage Author's `design/` folder: `DESIGN-GUIDE.md`,
`REVAMP-CHECKLIST.md`, `icons.json`). What moved where is in `docs/editor.md`, "The window". In short: a navy bar (Save, Capture, Check the
book, Export, Search), nine menus holding every command, an Add and a "..." button on each pane, three buttons and a "..." on each
picture, Properties as sections that open and close, Ctrl+K command search, Ctrl+/ Keyboard keys, and every dialog with a Close button and
its row of buttons kept in sight.

Choices made without asking (each is easy to change):
- **The colour** is the gold of the icon: `#ffcd28` for the name on the navy bar (11.5:1), and a deeper gold `#7d5e00` for the filled
  buttons, the chosen tab and the icons in menus (white words on it 6.1:1; on its tint 5.5:1). It sits close to the suite's colour for
  warnings, but warnings always have words or a symbol too.
- **The name** in the bar is still OpenExplainer. Jason called it "OpenStage-Explainer"; the icon file says OpenCapture. Renaming the
  program is his call (it would touch the window title, the installer, the docs and the user guide).
- **The navy bar's four buttons** are Save, Capture, Check the book and Export (Export filled). There is no Undo in OpenExplainer to put there.
- **Each picture** keeps Edit description, Callouts and Drawing as buttons; Picture view, Draft callout text, Replace the picture file
  and Remove picture are in its "..." (which carries the old buttons' data markers, so the book check's Go to still lands on it).
- **Find and replace in titles** is hidden until Chapters > Find and replace in titles... (Escape or its Close puts it away).
- **The block buttons** (Move up, Move down, Comments, Conditions, Delete) stay as words, smaller; they say counts ("Comments (2 open)")
  that an icon alone would lose.

Tried in a browser (Vite, with a stand-in for the desktop shell, so no window opened on Jason's screen): a 42-step check by keyboard and
mouse, at full size, 375 and 320 pixels wide, 256 high, and in a high-contrast theme, and OpenStage Author's accessibility audit on the
window and two dialogs (no findings). Tests 569 (567 pass; the 2 that fail are the old `python3` ones). `npm run build` works.
**Not tried in the program's own window, with a screen reader, or on a real project with many pictures.** The user guide
(`docs/user-guide/`) and its PDFs still show the old window; they need new pictures. (The refreshed guide is in Jason's Documents folder,
see the next section; the copy here has not been replaced.)

For Jason to try by hand:
- Open a real project: is everything where you would look for it? Write down anything you would move.
- F10 and the arrow keys through the menus; Ctrl+K and type "capture" or "word"; Ctrl+/.
- A picture's "..." (Picture view, Replace, Remove), and Check the book > Go to on a picture problem.
- With NVDA: the menus ("File, menu, collapsed"), a section heading in Properties ("Index terms for this topic, button, collapsed"), and a dialog's Close button.
- Windows high contrast: the chosen tab and the chosen chapter should be filled in the system's highlight colour.

## The five manuals refreshed for the suite's look (2026-11-12, overnight)

Jason, 2026-11-11: all five products (OpenStage Capture Express, OpenStage Recorder, OpenStage Assess, OpenExplainer, OpenStage Author) have
the new look, so every manual, full guide and Quick Start, needed new pictures and text. He approved a plan, said "Yes, you may download and
install the most recent versions" and "Do all five, including yourself. I am going to bed". All five were made with OpenExplainer's own MCP
tools. Nothing was committed or pushed for this.

- **Builds documented** (installed on his PC at 23:21 on 2026-11-11, installer hashes matched the release pages): Capture Express 0.1.0 alpha 2,
  Recorder 0.1.0 alpha 2, Assess (OpenAssess) 0.1.0 alpha 24, OpenExplainer 0.2.0 alpha 2, Author 0.1.0 alpha 3. **Signed builds of every one
  (Express alpha 3, Recorder alpha 3, OpenExplainer alpha 3, Assess alpha 25, Author alpha 4) were published at about 23:07 local, minutes
  before the downloads. Their release notes say each is the same program as the one documented (only the signing is new).** On 2026-11-12,
  after Jason said "Yes, change them", the VERSION variable of each project was changed to the signed number (Express 0.1.0 alpha 3, Recorder
  alpha 3, OpenExplainer 0.2.0 alpha 3, Assess alpha 25, Author alpha 4) and every export was made again. The checked-against sentences still
  name the build that was checked (alpha 2, alpha 2, alpha 2, alpha 24, alpha 3) and say the signed build was not downloaded or run; the
  sentences that said "the installer is not signed" were rewritten from the signed release notes (Windows SmartScreen may still warn because
  the signer is new). Topic 2.1 is Needs recheck in all five (nobody has installed and run a signed installer by hand). No picture was
  retaken and no program was reinstalled; the installed programs are still the unsigned builds. Each project has a snapshot "Before the version
  labels (2026-11-12)" and each notes file a last section "Version labels changed". Scripts: `Manual tools\versions-2026-11-12\`.
- **Results (guide pages, Quick Start pages):** Capture Express 70 and 4 (3 tasks); Recorder 58 and 10 (6 tasks, 45 topics, 6 new); Assess 85
  and 12 (7 tasks, 71 topics, 14 new, a new Chapter 9 on tests with answer sheets); OpenExplainer 114 and 22 (11 tasks, 2 new topics, 60 new
  pictures, 4 old ones stay because they need a real capture); Author 164 and 17 (14 with pictures on the left; 8 tasks), 108 topics (10 new,
  72 changed), 89 new pictures, four Short guides remade. Each manual folder has a note "What changed in the ... manual (2026-11-11).md"
  (what was done, verified and not tried, the Needs recheck topics, decisions to look at, faults found in the program), a folder
  `Before the 2026-11-11 refresh` with the old files, and a project snapshot of the same name. The older plain-named OpenExplainer project
  `OpenExplainer User Guide.openexplainer` was not touched; the one that was changed is the "(control marks, 2026-11-01)" one.
- **Method and tools:** saved in `%USERPROFILE%\Documents\Manual tools\` (README.txt there). Pictures are page screenshots of a COPY of the
  installed program started with its own browser profile and a debugging port (`shared\rc_lib.mjs`), no mouse and no screen copy; callout
  boxes come from `getBoundingClientRect`; Capture Express (Rust) uses its own picture switches plus Windows UI Automation. One MCP session at
  a time (`mcp.json` holds one folder; `mcp_lib.mjs` sets it and puts it back; it was found enabled for the OpenStage Guide Manual folder
  and was restored each time). Traps are in the memory notes `docs-refresh-2026-11-11` and `manual-making-toolkit`.
- **Faults in the programs found while doing it** (details in each note; nothing was changed in any repository): Recorder, the computer check's
  Camera line has command-line wording, a finished practice still offers "Edit the recording I just made", its Settings shows the full folder
  path with the Windows user name, no About screen. Assess, the Folders panel keeps "0 questions" after filing until reopened, Ctrl+S then
  leaving still asks "Save your changes?" once, a repaired question loses its "Replaced by your answer" check, the window still says
  OpenAssess. OpenExplainer, four messages still say "toolbar" (Conditions in Properties, Reuse window, Snippet list, Export window with no
  guide), a new project says "Unsaved changes" rather than "Not saved yet", a normal copy ignores the APPDATA variable (Tauri), the Export
  window is very tall. Author, the About, AI services and MCP windows print the full path with the Windows user name, START-HERE.md still
  says 41 MB, a "Content" section sits inside the Content tab, the smallest example shows "1 warning" before any change.
- **Still open:** the `docs/user-guide` copy in this repository is still the 2026-10-23 guide (not replaced; ask Jason). The Documentation zip
  in Documents was remade. The scratch folders `C:\Users\Public\Documents\OpenStage Recorder Pictures`, `OpenAssess Pictures`,
  `OpenExplainer Pictures`, `OpenStage Author Pictures` and `OpenStage Express` can be deleted. A person must still read every guide.

## Still open (ask Jason, do not guess)

- **Shipping (first installer built and tried 2026-10-23, see `docs/release.md`):** a per-user NSIS installer builds (`Build Installer.bat`) and the installed program passes a smoke test (`Test Installed App.bat`) and the MCP check; an install, an upgrade over it and an uninstall were tried silently. The installer had been missing the capture helper (fixed). Still open for Jason: code signing (SmartScreen warns on an unsigned installer),
  Windows on ARM (a download and an ARM build of the helper and the AI program), the publisher name shown in Add or Remove Programs, a clean-PC or second-account install (this PC is Windows 11 Home, no Sandbox), the interactive wizard, a screen reader on the installed program, whether a project file should open by double-click (no file association yet), and the identifier `org.openexplainer.app` (ends in `.app`; changing it moves the data and the 2.7 GB model).
  Known and not fixable from OpenExplainer: the real AI server keeps running about 25 seconds after the app is closed or killed.
- PDF export: answered 2026-10-21 (Rust in the shell, see item 14). Open: how closely the printed look should follow the planned book design (fonts, running headers, chapter openers).

- Short guides (built 2026-10-21): please confirm the choices I made without asking (HANDOFF item 12): a guide takes only the numbered steps and boxed notes of its topics; each step is headed "Step N"; close-ups
  are on by default; the left layout shows the picture and a close-up because a step holds one picture (the design says up to three: should a step be able to hold more, such as a result picture?); the step
  number marker is dark blue and 2.5 percent of the width in radius. Also the Step 5 defaults: a named style is applied by copy, a marker's label is typed, and a mark saved with low contrast keeps a record.
- Qwen 3.5 (Jason, 2026-10-21: Apache 2.0 is fine; default Qwen 3.5 at 4B): the licence of the exact files is read and written up in `docs/local-ai-plan.md` section 5 (all permissive). The four points in plan section 7 were confirmed by Jason on 2026-10-21 (item 18).
- MCP server: built (item 17). Open: try it with a real assistant; whether an assistant should also be able to click and type in the program itself (now it does that with its own tools); the log's place and a way to see it in the app.
- The book index: built (item 16). Open: whether it needs sub-entries and "see also", and a rule in the book check for topics with no terms.
- Which page styles to include; how much detail per feature in the OpenStage book.
- The name "OpenExplainer" has not been checked for conflicts on GitHub and elsewhere.
- Capture helper: should the window list also show a program's dialogs (marked as belonging to it) so a native dialog can be captured by itself?
  Region capture can also take one.
- Capture helper: Windows 11's rounded corners leave a few black or background pixels in the picture's corners. Save with transparent corners, or leave?
- Jason, please check by hand (the tests cannot): Save as, New project, Open the saved file, and see that the click pictures, the circle settings and each picture's circle choice are back; and a screen reader on the Capture dialog, the review list and the circle settings.
- Capture: should the wait be remembered between runs of the app (now it is only remembered while the app stays open)? Should there be a way to cancel
  a wait from the keyboard without Alt+Tab, for example a global hot key (it would need a new permission and a plain-words explanation)?
- Capture: whether "Bring the window to the front first" should be on by default (it is off, because the keyboard is then with the other window and
  Escape does not reach the Cancel window, and it changes which window is on top).
- Steps 1 and 2 leftovers: more double-click scripts (build, tests), keyboard and screen reader pass, ARM check.

## Security review, 2026-11-13 (0.2.0 alpha 4)

An independent review (no high or medium problems) asked for these, all done in one round: a project file's pictures and variables are checked when it is opened
(`src/project/picture-check.ts`, `tests/picture-check.test.ts`) and the Project variables dialog builds its rows from elements; window captures are saved as
"Window capture <n>" and the JSON export leaves capture details out unless asked (`include_capture_details`); MCP needs the new "Let an assistant capture
windows" setting for every capture and for window titles, and follows links before its folder check; the AI program gets its password from LLAMA_API_KEY
(not its command line) and Windows is asked which program listens on its port; the AI program is llama.cpp b12359; vite 6.4.5; the installer carries the web
view's setup; `tools/build-installer.mjs` builds (and with `--sign` signs and checks) a release without the PC's folder names; the workflow only builds; the zip
reader caps what a file unpacks to; a PDF is printed only into its work folder and only a capture's own picture can be cropped; the help site has a content
security policy; Help, Check for updates (`docs/update-check.md`); generic names for assistants, AI services and screen readers. `docs/code-signing.md` says
how a release is made now.

## The core round, 2026-11-16 (the OpenExplainer development list of 2026-11-15)

Jason sent the list (`OpenExplainer Development List.docx`, five items in build order) and said: build on the shared core as published (`openstage-core`, read its `CORE-NOTES.md`; never copy or reimplement its code; note what it lacks in `CORE-REQUESTS.md`), keep building, put what only he can check in `TESTING-TODO.md`, never describe the tool as an alternative to a named product.
Work was done on the branch **`core-round-2026-11-16`**, then fast-forwarded into `main`, pushed and released as the signed pre-release **0.2.0 alpha 5** on 2026-11-16 (`docs/release-notes-0.2.0-alpha.5.md`; nobody has installed it by hand yet). **No project format change** (still version 21). `CLAUDE.md` was changed to say OpenExplainer now builds on the core by tag.

| Item | State | Where |
| --- | --- | --- |
| 1. Read C1 recordings | **Built and tested.** The capture helper depends on the core's capture crates by tag `capture-v0.1.0` and has `read-recording` and `recording-frames`; Insert, Import a recording...; MCP `import_recording`. A test cuts real pictures out of a real MP4. Not tried: a real recording with a click log (his have none) | `docs/recording-import.md`, `capture-helper/src/recording.rs`, `src/capture/recording.ts`, `src/recording-dialog.ts` |
| 2. Send to Author and Studio | **Studio built** (File, Send a guide to Studio...; MCP `export_studio_script`; validated by Studio's own validator). **Author not built**: it has no way to receive still steps, so it is request 1 in `CORE-REQUESTS.md` | `docs/send-to.md`, `src/export/studio-script.ts` |
| 3. C2 on the outputs | **Not built: the core has no C2 yet.** Request 2 in `CORE-REQUESTS.md` says what OpenExplainer needs and what it checks already (the list's reason was out of date) | `CORE-REQUESTS.md` |
| 4. Own key, draft tool, picture model | **Own key and `draft_text` built** (own key: Windows DPAPI in `src-tauri/src/keys.rs`, a "this is what will be sent" window, three services; draft tool: built-in model only, never a key, facts back when no model). **Picture model: a decision for Jason**, written up, not made | `docs/ai-keys.md`, `docs/picture-model-decision.md`, `src/ai/cloud.ts`, `src/mcp/draft-tool.ts` |
| 5. Outside checks | **Scripts only**: `Check EPUB.bat` and `Check PDF.bat` (EPUBCheck, veraPDF; they ask before downloading). Nothing was downloaded or run | `docs/outside-checks.md`, `tools/outside-checks/` |

Choices made without asking (all in the docs named): the picture is taken 100 ms before a click; a recording's text boxes never keep a name (the log does not say which is a password box); a double-click is the same button within 500 ms and 4 pixels; a click with no kept name, or a step with no click, becomes a spoken-only step in a Studio script
(Studio cannot click what it cannot name); no model is chosen for OpenAI or Google (names change) and Anthropic starts at `claude-sonnet-5-5`; the key is read at the moment of a question and the page sees it only then; the send window starts on "Do not send"; an assistant over MCP never uses a key.
The line in his message about switching PrismQDA to the core's statistics tag was **not** done: it is not in this repository (no PrismQDA folder exists on the PC); it belongs to that session.
Tests: TypeScript 629, helper 87, app shell 53. `docs/local-ai-plan.md` parts 7 and 8 are now done (see `docs/ai-keys.md`).

## Small fixes after the manual session's check of alpha 5, 2026-11-18

The manual session unpacked the signed alpha 5 and sent a fault report. Read against the code, five were small and are fixed on main (commit 71f7a90; not yet released, they reach readers in the next alpha):

- The Studio script is written as version 3 (it was 2; Studio reads 2 as 3 with a warning). Version 3 only adds a step's optional `describe`, which is not written.
- Four messages said "toolbar" (Conditions line, Snippet list, Reuse window, Export window with no guide); they now say Book menu.
- The Cancel and Stop windows open at the top right of the screen the program is on, not always the main screen (`bar_corner` in `src-tauri/src/capture.rs`; a screen left of or above the main one has negative numbers, which the old code pulled back onto the main screen).
- "Cut 1 of 1 pictures" is singular; the review window says "brought in", not "captured", for a recording.
- A book with no file says "Not saved yet" (it said "Unsaved changes"); a step whose control name ends in dots no longer ends in four dots.

**Import a recording made no first callout** (a recording has no outline of the clicked item, and alpha 5's notes, `docs/recording-import.md` and the tool description said it did). Jason chose to draw a small click box: `calloutFromClick` in `src/project/callouts.ts` now makes the same small box round the click that a click on the window itself gets (5 percent of the picture's width, at least 40 pixels) for any click with no outline, named when the name was kept (a button or a menu). It is a guess at where the item is, so the Callouts window says so and the author can move or resize it. A live click that Windows gave no outline for gets it too.

Left for a live check: Escape on the Send window also closing AI help; "5 clicks" against "Cut 1 of 1"; the 16 by 16 window at 0,0 in MCP mode; the tall Export window; Suggest terms below the fold; menu-picture callout letters over the next row. Settings files from alpha 3 and before read as "assistant capture off" on purpose.
Tests: TypeScript 631, app shell 54 (one new, for the corner of a screen).

## Security recheck hand-off, 2026-11-24

The independent security recheck of alpha 5 (nothing High or Medium) left a hand-off of small items. Done on main (commit 4703320, then the `url` update below), pushed on 2026-11-25 without a tag, not released:

- **Words.** The three service names are now just "OpenAI", "Anthropic" and "Google" (the notes after each name that said whose chat product it belongs to are gone), and each key help says "It is not your account password". Comments in `keys.rs` and `ai.rs` and the alpha 5 notes file no longer name chat products; a test keeps the names and key help clean (`tests/ai-cloud.test.ts`). The `ai.rs` test model names are neutral.
- **Every copy of the key** is removed from a service's error words (`replaceAll`; an empty key is skipped). Test: a service that echoes the key several times.
- **Only the main window can use a key.** `ai_key_set`, `ai_key_status`, `ai_key_get` and `ai_key_delete` each call `check_window(window.label())` first (`src-tauri/src/keys.rs`, test `only_the_main_window_may_use_a_key`, which also counts the four checks). This was done in code and not with an app manifest in `build.rs` because a manifest makes Tauri refuse **every** app command that has no permission (about fifty, used by the main window and four kinds of helper window): see `has_app_acl` in Tauri's `webview/mod.rs`. That would need a live check of every window.
- **Uninstall.** `docs/ai-keys.md` says saved keys stay in the app data folder unless "Delete app data" is ticked.
- **`url` 2.5.8 to 2.5.9** in `src-tauri/Cargo.lock` (security notice RUSTSEC-2026-0592, published 2026-11-20, after the hand-off was written), with its small companion `form_urlencoded` 1.2.2 to 1.2.3. Both versions were already in the local cargo cache, so nothing was downloaded; both are MIT or Apache 2.0 and `Check Licences.bat`'s check passed. `cargo update` also tried to move one unrelated entry (`cssparser-macros` from `syn` 3.0.9 to 2.0.119); that line was put back so only these two crates changed. The capture helper's lock file has no `url`. App shell tests after the update: 55 passed, 1 ignored (the PowerShell timing test below passed this time, which fits it being flaky and not a result of these changes).

**Jason's decisions, 2026-11-25.** The three company names stay on the choice buttons and in the AI help words (they are parts of the tool, and the person must see where their text goes). Anthropic keeps `claude-sonnet-5-5` as its starting model. For the send window he left it to Claude's judgment, and it stays as agreed in the AI plan of 2026-10-21: shown once for each service each time the app opens. Showing it again would need a request kind that does not exist yet and adds windows to click through, and the first window already shows the exact words and where they go. If a whole chapter is ever sent, show how much will be sent rather than add another window.
`main` was pushed with no tag and no new alpha, so these commits reach readers in the next alpha. On GitHub: Dependabot alert 10 is dismissed as "not used" (glib is in the Linux web view only), the stale Dependabot pull request 1 is closed, and the published alpha 5 notes no longer name the two chat products (the starting model name was kept). `CLAUDE.md` is no longer tracked: it is in `.gitignore` and the file stays on this PC, but a new clone or worktree will not have it, and earlier commits still contain it (only a history rewrite would remove it, which is not decided).
The five old unsigned draft releases were deleted on 2026-11-25 (`docs/code-signing.md`); the tags and the published pre-releases are untouched. Still open: whether to rewrite history (the old commits that carry the personal email address and the assistant trailer, and the old copies of `CLAUDE.md`).
Tests: TypeScript 633, helper 87, app shell 55 and 1 ignored. `capture::clicks::tests::a_helper_that_falls_over_part_way_still_gives_back_its_clicks` (a stand-in helper made with PowerShell) fails on this PC more often than not, **also on an untouched copy of HEAD** (it passed once in three runs there); it is a timing test, not a result of these changes.

## Release 1.0.0, made ready 2026-12-02 (the first full release)

Jason asked for the signed 1.0.0 release to be made ready from `main` at 4cb57a0 (security cleared; the redraw and Test the AI fixes are on it). What was done, in one commit, tagged `v1.0.0` (annotated, made as jasonswrench-beep):

- **Version 1.0.0 in all nine places** (`package.json`, `package-lock.json` twice, `tauri.conf.json`, both `Cargo.toml` and `Cargo.lock`, `src/mcp/main.ts`) and `RELEASE = "1.0.0"` in `tools/build-installer.mjs`. **`tools/check-release.mjs`** says whether they all agree with `RELEASE`, with the tag and with `docs/release-notes-<release>.md` (the first test in `tests/check-release.test.ts` reads the real files, so a release cannot be tagged with one left behind). `build-installer.mjs` has a new `--check` flag: with `--sign` it checks the AI program is the pinned build and signing is ready, then stops without building.
- **`docs/release-notes-1.0.0.md`**: plain words, no comparison with any product, what has NOT been tried. It does not state the setup's SHA-256 (known only after the build); the release page and the `.sha256.txt` carry it. README's Status paragraph now opens with 1.0.0; `docs/code-signing.md` says how a full release differs from an alpha and describes the Desktop file.
- **No format change** (still version 21), no code change in the program itself apart from the version.
- **`BUILD SIGNED CAPTURE RELEASE.bat` on Jason's Desktop** (not in the repository, like the PrismStatistics one it follows; only its `$tag` line changes for the next release). Double-click it for the real build. With the word `CHECK` after its name from a command window, it does everything up to the Azure sign-in: tools present, checkout is exactly the tag and clean, commit and tag made as jasonswrench-beep with no attribution line, tag the same on GitHub if it is there, `check-release`, `npm test`, type check, licence check, `build-installer --sign --check`. It then signs in (Jason signs in, in the browser), runs `node tools/build-installer.mjs --sign`, signs out, and checks the setup's signature, timestamp and SHA-256 again. It pushes, tags and publishes nothing.
- **Checks before the tag:** TypeScript 637 pass (633 and four new), capture helper 87 and app shell 55 (1 ignored) with `cargo test --locked`, the licence check (Rust crates included), the type check.
- **Order from here (docs/code-signing.md, steps 4 and 5):** Jason runs the Desktop file and tells Claude "Build is done"; Claude checks the setup as for earlier releases (hash, signature, a silent install and the smoke and MCP scripts), pushes the tag `v1.0.0` (starts only the unsigned check build), and, with Jason's yes (the repository is public), makes the release with exactly the setup and its `.sha256.txt`, titled "OpenExplainer 1.0.0", adding the SHA-256, the commit and what the installed copy was checked with to the notes on the release page. Whether it is published as a full release or a pre-release is Jason's call (the update check counts both, and a final release sorts after the alphas). The tag is **not pushed yet**, on purpose: the project rule is that a tag never moves, so if the build needs a change it is a new commit and `v1.0.1`.
- **Release security check, 2026-12-02 (after the first signed build):** passed with one Low, `cookie` 0.18.2 in `src-tauri/Cargo.lock` (RUSTSEC-2026-0594, Dependabot alert 11), pulled in by tauri, tauri-runtime and wry. Fixed with `cargo update -p cookie --precise 0.18.3`: the lock file's cookie entry (version and checksum) is the only change, and the capture helper's lock has no cookie. Because the tag had never been pushed, it was moved to this fix commit (the earlier setup, built from the first 1.0.0 commit, was therefore not released) and the signed build was made again. TypeScript 637, app shell 55 (1 ignored) and the licence check pass on the new lock. The Desktop file's Azure sign-out was also repaired that day (its flag is now `$global:`, because under `[scriptblock]::Create` a plain variable and `$script:` are different places and the sign-out never ran).

Traps met on the way (both only in this assistant's session, not on Jason's PC): a session's PATH was 16,720 letters long, which Windows' command window cannot read, so `npm.cmd`, `node tools/check-licences.mjs` (it starts `cargo` through the command window) and anything else that goes through it said "'node' is not recognized" or "'cargo' is not recognized". Dropping repeated folders from PATH (the Desktop file does this itself, and stops if it is still over 8,000) fixes it. Run the TypeScript tests with `node --test tests/*.test.ts` when `npm.cmd test` will not start.

## Housekeeping on Jason's PC
