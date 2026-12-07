# OpenExplainer 1.1.0

OpenExplainer is a free, open-source (Apache 2.0) program for making still-image tutorials and how-to books from screen captures. From this version it also runs on Apple silicon Macs (macOS 14 or later), where it is called **OpenStage Capture**. Everything works by hand. The AI help and the assistant access (MCP) are optional and off until you turn them on.

On Windows this is an update to 1.0.0: run the new setup and it updates the copy in place, keeping your projects, your settings, your saved keys and a downloaded AI model. The project format is still version 21, so a project moves between 1.0.0, 1.1.0 and the Mac freely.

## What is in this release

- `OpenExplainer-1.1.0-Setup.exe`: the installer for Windows on a 64-bit Intel or AMD PC. It installs for the person who runs it, with no administrator rights. The built-in AI model (about 2.7 GB) is not in it.
- `OpenExplainer-1.1.0-Setup.exe.sha256.txt`: its SHA-256.
- `OpenStage-Capture-1.1.0-mac-apple-silicon.dmg`: the Mac app. Open it and drag OpenStage Capture to Applications.
- `OpenStage-Capture-1.1.0-mac-apple-silicon.dmg.sha256`: its SHA-256.

The same numbers are at the foot of this page. Windows on ARM is not built yet.

## New: OpenStage Capture on a Mac

- **Capture still pictures** of a window, a screen, a rectangle, or click by click, through the Mac's own screen capture and accessibility services. The Mac asks you, in System Settings, Privacy & Security, to let OpenStage Capture record the screen, and for click by click the other permissions it names, in plain words.
- **Bring in a recording** made by OpenStage Recorder or Author, as on Windows.
- **Your own AI service keys** are kept in the Mac's login keychain. The built-in AI model is downloaded only when you turn it on, as on Windows.
- **Projects open from the Finder** by double-clicking them.
- Everything else, the editor, the checks and every export, is the same program as on Windows.

## Changed on Windows and the Mac: the PDF

- **A book or a guide is made into a PDF by the OpenStage suite's own PDF writer**, not by printing the preview. The PDF is tagged for screen readers (PDF/UA-1): headings, lists, tables, pictures with their descriptions, links and the contents are marked, and a sample book and guide passed an outside PDF/UA-1 checker (veraPDF). The contents carries page numbers; links between topics and the index give topic numbers. The header, footer, page numbers and title page follow the book's look. The text is set in the writer's own font, Source Sans 3.
- If the writer cannot place a picture or show a character, the export's notes say so.

## Keyboard and screen reader

No window of the program changed on Windows, so keyboard use, focus order and screen reader output are as in 1.0.0. The PDF a book makes is tagged for screen readers as described above. On a Mac the program has not yet been tried with VoiceOver by a person.

## Signed

The Windows setup file and every program inside it are signed by **Jason Wrench**, and every signature carries a timestamp. To see it: right-click the downloaded file, Properties, Digital Signatures. The Mac app is signed and notarized by Apple.

## What has NOT been tried

- **Nothing in the Mac version has been run on a real Mac by a person.** It was built, signed, notarized and checked on a GitHub Mac.
- **The new PDF has not been made from the program's own Export dialog by a person**, on Windows or the Mac. It was made from a real project through the same code the dialog uses, and checked with veraPDF.
- Everything the 1.0.0 release lists as not tried still holds.
