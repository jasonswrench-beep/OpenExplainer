# Double-click scripts for a Mac

The Mac versions of the scripts you would run yourself on a Mac (the owner's choice 8a, 2026-12-06): open the app from this
folder, and run its tests. Building the release `.dmg` is done by GitHub (`.github/workflows/mac.yml`), so there is no build
script here.

- **Open OpenExplainer.command** builds the capture helper, fetches the AI program the first time, and opens the app (it is
  called OpenStage Capture on a Mac) with its Mac settings. Close the app's window to finish.
- **Test OpenExplainer.command** runs the TypeScript tests, the capture helper's tests and the app shell's tests on the Mac.

Each needs Apple's command line tools (the script asks the Mac to install them), Node.js (nodejs.org) and Rust (rustup.rs); it
says which is missing. The first run takes several minutes.

If the Mac says a script "cannot be opened", Control-click it in the Finder, choose Open, then Open again. That happens when
the folder came from a downloaded ZIP; a folder fetched with git is not asked about.

Not yet run on a real Mac.
