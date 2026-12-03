# OpenExplainer 1.0.0

OpenExplainer is a free, open-source (Apache 2.0) Windows program for making still-image tutorials and how-to books from screen captures. Everything works by hand. The AI help (a small model that runs on your own PC, or your own key for an AI service you choose) and the assistant access (MCP) are optional and off until you turn them on.

This is the first full release. Every earlier one (0.1.0, 0.1.1 and the 0.2.0 alphas) was a pre-release. It has everything they had, and the changes below since 0.2.0 alpha 5.

## What it does

- **Capture still pictures** of a window, of a rectangle of a screen (typed, or dragged out on a snapshot), click by click, or from a recording made by OpenStage Recorder or Author. A capture has a time limit and a Cancel window that is always in view, and the program never captures its own window.
- **Write the book** in a block editor: chapters and topics, numbered procedures, callout boxes, lettered callouts on pictures, drawn marks, click circles, comments, links between topics, snippets and conditions, and an index.
- **Check it**: a contrast check that only warns, a book check, and an optional accessibility check before export. None of them blocks anything.
- **Make the outputs**: a printed-quality book as a tagged PDF or a Word file, a help site, an e-book, JSON with the pictures, Markdown, short step-by-step guides in two layouts, a Word review copy, and a file for translators. A guide can also be sent to OpenStage Studio as a script.
- **Optional AI help**: the built-in model (downloaded only when you turn it on, with progress, resume and cancel) or your own OpenAI, Anthropic or Google key. A window shows exactly what would be sent, and where, before the first question to a service each time the program opens, and it starts on "Do not send".
- **Optional assistant access (MCP)**: off until you turn it on, limited to the folder you name, and it never uses your key.

A project is one file, `Name.openexplainer`. The project format is still version 21, so a project moves between this release and the earlier alphas freely.

## What changed since 0.2.0 alpha 5

- **Import a recording now makes a first callout.** A recording does not say how big the clicked item was, so the callout is a small box round the click, named when the name was kept (a button or a menu). It is a guess at where the item is: the Callouts window says so, and you can move or resize it.
- **The Studio script is written as version 3**, which Studio reads as it is.
- **The Cancel and Stop windows open at the top right of the screen the program is on**, not always on the main screen.
- **Page and preview redraw.** After Accept in Drafts the page no longer goes on saying it is empty until you choose the topic again, and after OK in Project variables the print preview shows the new value at once. The keyboard goes back to where you were.
- **Test the AI** now tries the built-in model as it is ticked in the window, before you press Save, and keeps nothing.
- **Plainer words.** Four messages that said "toolbar" now say Book menu; "Cut 1 of 1 pictures" is singular; the review window says "brought in" for a recording, not "captured"; a book with no file says "Not saved yet"; a control name that ends in dots no longer ends in four.
- **Your own key, tightened after a security recheck.** The three services are named plainly (OpenAI, Anthropic, Google) and each key help says it is not your account password; every copy of a key is removed from an error that a service sends back; only the main window can save, read or delete a key. The web address library the program uses (`url`) is updated to 2.5.9 for a security notice (RUSTSEC-2026-0592), and the cookie library that comes with the program's window toolkit (`cookie`) to 0.18.3 for another (RUSTSEC-2026-0594). The program's window loads only the program's own pages, so the risk was small; both are updated anyway.
- **Uninstalling** leaves your saved keys on the PC unless you tick **Delete app data** on the uninstaller's page. `docs/ai-keys.md` says so.

## Signed

The setup file and every program inside it are signed by **Jason Wrench**, and every signature carries a timestamp. To see it: right-click the downloaded file, Properties, Digital Signatures. Windows SmartScreen may still warn on the first downloads of a new signer; if it does, choose **More info**, then **Run anyway**, but only if the file came from this page and its checksum matches.

## What is in this release

- `OpenExplainer-1.0.0-Setup.exe`: the installer for Windows on a 64-bit Intel or AMD PC. It installs for the person who runs it, with no administrator rights, and updates an installed copy in place, keeping your projects, your settings and a downloaded AI model. The built-in AI model (about 2.7 GB) is not in it.
- `OpenExplainer-1.0.0-Setup.exe.sha256.txt`: its SHA-256. The same number is on this page.

Windows on ARM is not built yet.

## What has NOT been tried

- **No screen reader has been used by a person** on the whole program. Machine checks of the windows were made, and a script for a person with NVDA is in `docs/screen-reader-pass.md`; its results are not in yet.
- **No real key has been tried** with any of the three services. In particular, whether Anthropic's service answers a request from the program's window (it needs a special header) is not known.
- **A Studio script has not been recorded against a real program.**
- **Only part of a real recording has been read.** Two button clicks from OpenStage Recorder were found and cut. Their names were not kept, because the recorder noted them as "text". Menus, a text box and a double-click from a real recording have not been tried. The picture is taken 100 milliseconds before a click; that number may need changing.
- **Screens set to 125 or 150 percent** are only tried with made-up numbers for a recording's click place.
- **No outside checker has been run** on an e-book or a PDF. `Check EPUB.bat` and `Check PDF.bat` (in the source, not in the installer) are ready and ask before downloading anything.
- **The two redraw fixes and the Test the AI fix** were tried in a demo build, not in a build of this release.
- Everything the earlier releases list as not tried still holds. What the installed copy of this release was checked with, after it was built, is written on this page.
