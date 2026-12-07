# OpenExplainer

[Roadmap & Feature Requests](https://app.productbridge.io/widget/784db895-cb64-45f4-9bde-4645df4aa083?tab=roadmap)

A free, open-source tool for making still-image tutorials and how-to books from screen captures.
Licensed under Apache 2.0.

OpenExplainer is built for people who need to document software: capture a screen, write the steps,
add numbered markers and callouts, and publish a printed-quality book or short step-by-step guides.

## Status

Version 1.1.0 is the current release (what it holds and what has not been tried: `docs/release-notes-1.1.0.md`). It is built for Windows on a 64-bit Intel or AMD PC and, new in 1.1.0, for Apple silicon Macs (macOS 14 or later), where it is called OpenStage Capture; Windows on ARM is not built yet. The signed setup file is on the Releases page.

What it does, in the order it was built: you can create a project, build a chapter and topic tree with numbering and status, and save and open it as one file, such as Test1.openexplainer. You can import PNG and JPEG pictures into a topic, each with a description. Screen capture is built as a separate small program, the capture helper: it can list your open windows and capture one, list your screens, and capture a rectangle of the screen. In the app, **Capture into the selected item** (in Pictures) uses it to capture a window or a rectangle of a screen, with a 20-second limit and a Cancel window (see `docs/capture-helper.md`). A rectangle can be typed as four numbers or dragged out on a snapshot of the screen (**Select on the screen**). A **wait before capturing** (0 to 60 seconds) lets you open a menu in another program first. Choose **Click by click** in the Capture dialog to capture every click you make in another program, each as a picture of the whole screen with a note of what was clicked; you review them, describe each one and keep the ones you want. A click picture can show a transparent circle on the click (**Click circle settings**, set for the book and for a quick guide, and per picture). Each topic has a **page** written in a block editor (paragraphs, headings, pictures, numbered procedures and callout boxes, with bold, italic and control-name marks), in a three-pane window (see `docs/editor.md`). A picture can have **lettered callouts**: a marker with a letter, a line to the part of the picture it names, and an entry under the picture with its name and a sentence. A click picture gets its first callout by itself from the item that was clicked, and callouts are added, moved, re-ordered and deleted in a **Callouts** dialog with typed numbers. A picture can also be shown **whole, cropped to a region, or zoomed in on its click** (a **Picture view** dialog for each picture, and **Zoom settings** for how close a zoom goes, one for the book and one for a quick guide); the picture file itself is never cut. Callout outlines, callout markers and crop regions can be drawn, moved and resized on a sample picture with the mouse, or moved and resized with the arrow keys, and the typed numbers stay beside them. Comments can be left on any block and listed across the book. The page can be seen as a **print preview** (the whole book drawn as sheets, with a contents list, chapter openers and notes for the writer, such as pictures that will be too small on paper) and as a **help site preview** (the contents tree, breadcrumbs and Previous and Next links). A **Drawing** dialog puts arrows, text boxes, rectangles and numbered markers on a picture (kept beside it, never burned in), with colours chosen from a short list, a contrast check that always warns in plain words but never stops you, alternative text on every mark, and named colour styles such as Warning. **Check the book** is an optional check before you export: it lists, in plain words, pictures and marks with no description, colours that are too close, callouts with no name or sentence, empty topics and blocks, missing picture files, variables with no value and pictures too small to read on paper, and you can go to each, ignore one, or ignore all of a kind (saved with the project). **Export** makes a help site (a folder of web pages with search), JSON with images (which can be imported back) or Markdown, each as a zip file, or the whole book as a **Word** (.docx) file with real styles, a contents list and numbered steps; see `docs/exports.md`. **Guides** are short step-by-step handouts made from topics already in the book (nothing is written twice), in two layouts (picture on top, or pictures on the left with a close-up of the clicked spot), chosen per guide or per step, with the step's number on the clicked spot; see them in the **Guide preview** tab, and export one as a Word file (**Export**, Guide (Word)). The book and a guide can also be exported as a **PDF** made for paper (tagged for a screen reader, with bookmarks, a running header, page numbers and a contents list with page numbers). A setting in Zoom settings (off to begin with) zooms in on the click for the printed book when a picture would print too small. **Index terms** are proposed by the software from the book (titles, headings, control names, callout names), edited by hand in each topic's Properties and updated from the book without losing your changes; the **Index** button shows the whole index, which is in the print preview, PDF, Word, help site and Markdown. **MCP access** lets an AI assistant use OpenExplainer to document a program with nobody at the keyboard (it is off until you turn it on and name a folder; capture is one window at a time); see `docs/mcp.md` and run `Test MCP.bat`. **AI help** chooses who drafts text for you (nobody, to begin with, or a small AI model that runs on this PC); the built-in model can be downloaded (about 2.7 GB, with pause, resume and a check of the file) and tried with **Test the AI**. Press **Draft callout text** on a picture (or for a topic) and the built-in model writes a one-sentence explanation for each callout that has none, from words only (never the picture); the sentences wait in **Drafts**, where you change the words and press Accept or Reject on each, and none is in the book until you accept it. **Draft an opener for this chapter** and **Draft a chapter summary here** have the built-in model write two or three sentences for the top of a chapter, or a short summary of its topics for a Summary topic, from the book's own words; they wait in Drafts like the rest. **Suggest boxed notes for this topic** has the model suggest up to three Caution, Design Tip or other boxes, each resting on a sentence the topic already says (shown beside the note; you choose the kind and change the words). **Draft a procedure from the clicks** (no AI needed) makes one numbered step for each click picture of a topic, such as "Click Save." or "Tick Remember me.", from what the capture recorded, and adds it to the end of the page when you accept it. A **Writing style** box holds notes for the AI about how the book should read, and a list of **Words to avoid** (`file => document`). **Check the book** now also notes, by plain rules with no AI, a control named differently from the name the program showed when it was clicked, a step that starts with a verb that does not suit the control (Press for a button), and any word on your Words to avoid list. See `docs/local-ai-plan.md`.

**The look (2026-11-11).** OpenExplainer now has the look the OpenStage products share: a navy bar with Save, Capture, Check the book
and Export and a search box (Ctrl+K), a row of menus (File, Chapters, Insert, Write, Book, View, Review, Tools, Help) holding every
command, one Add and one "..." button on each pane, Properties as sections that open and close, and Help > Keyboard keys (Ctrl+/).
Every command is still there under the same name. Where each one is now: `docs/editor.md`, "The window". The buttons named in the
paragraph above are in those menus (Capture into the selected item is Capture, Import pictures into the selected item is Import pictures).

## What it will do

- Capture still images: a window, a region, click by click, or import a picture.
- Organize chapters and topics, with numbered procedures and callout boxes (Design Tip, Caution, Bright Idea, Power Tip, Time Saver).
- Annotate with arrows, text boxes, rectangles and numbered markers, with an optional click highlight.
- Warn about low contrast as you work (a warning only, never a block).
- Export a book as tagged PDF and Word, plus help site, JSON with images, and Markdown.
- Export short step-by-step guides in two layouts.
- Optional AI help (local Qwen 3.5, or later your own key for a hosted AI service). Everything works by hand without it.
- An MCP server so an AI assistant can help build documentation and eLearning.

## Running it

On Windows, double-click **Run OpenExplainer.bat**. The first run installs what it needs, which takes a few minutes.
You need Node.js and Rust installed. The script tells you if either is missing.

To check dependency licences, double-click **Check Licences.bat**. To get the small program that runs the built-in AI model ready for the app and its installer, double-click **Get AI Runtime.bat** (about 25 MB).

To try the capture helper, double-click **Test Helper.bat**, **Test Window List.bat**, **Test Window Capture.bat**, **Test Region Capture.bat** or **Test Click Capture.bat**.

## Shared pieces and what counts as installed

The OpenStage and Prism apps follow one rule for finding things on the computer:

- **Shared pieces live in one fixed folder each, directly under `%ProgramData%`** (found with Windows' known-folder call, not from the environment): the GPU Voice Pack in `%ProgramData%\GPU Voice Pack`, and voice models (speech recognition, voice detection, speaker models and voices) in `%ProgramData%\Voice Models`. Every app and both hubs (OpenStage Hub and Prism Hub) look for them there and nowhere else. A piece counts as installed only when its files are there and its folder can be changed only by the account that installed it, SYSTEM and the Administrators.
- **Apps are found where they are installed**: in Windows' installed apps list, or in the app's own per-user folder (`%LOCALAPPDATA%\<app name>`). Never on `PATH`.
- **Runtimes ship inside the app's own installer** (Node.js, Python, a speech engine). Nothing has to be installed separately, and an installed app never falls back to a copy it finds on `PATH`.

OpenExplainer uses no shared pieces. Its AI runtime (llama.cpp) ships inside its installer, and its AI model stays in its own data folder because no other app uses it.

## Licence

Apache 2.0. See `LICENSE` and `NOTICE`.
