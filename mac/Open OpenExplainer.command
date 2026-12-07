#!/bin/bash
# Double-click in the Finder to build OpenExplainer from this folder and open it (the Mac version of "Run OpenExplainer.bat").
# It is called OpenStage Capture on a Mac. Needs Apple's command line tools, Node.js and Rust; it says how to get each one if missing.
cd "$(dirname "$0")/.." || exit 1
finish() { echo; read -n 1 -s -r -p "Press any key to close this window."; echo; exit "$1"; }
echo "OpenExplainer (OpenStage Capture on a Mac): build and open from this folder."
echo
if ! xcode-select -p >/dev/null 2>&1; then
  echo "Apple's command line tools are not installed. A window will ask to install them: say Install, wait for it to finish, then double-click this again."
  xcode-select --install >/dev/null 2>&1
  finish 1
fi
command -v node >/dev/null 2>&1 || { echo "Node.js is not installed. Get the macOS installer from nodejs.org, then double-click this again."; finish 1; }
[ -x "$HOME/.cargo/bin/cargo" ] && export PATH="$HOME/.cargo/bin:$PATH"
command -v cargo >/dev/null 2>&1 || { echo "Rust is not installed. Get it from rustup.rs (it shows one line to paste in Terminal), then double-click this again."; finish 1; }
echo "Step 1 of 3: getting what OpenExplainer needs. This takes a few minutes the first time."
npm install || { echo; echo "THAT DID NOT WORK. Copy the text above and send it to the AI assistant."; finish 1; }
echo
echo "Step 2 of 3: building the capture helper, the small program that takes the pictures, and getting the AI program."
cargo build --release --manifest-path capture-helper/Cargo.toml || { echo; echo "THE HELPER DID NOT BUILD. Copy the text above and send it to the AI assistant."; finish 1; }
cp capture-helper/target/release/openexplainer-capture src-tauri/mac/openexplainer-capture-aarch64-apple-darwin || finish 1
[ -d src-tauri/runtime/llama-mac ] || node tools/get-ai-runtime.mjs --mac-arm64 || { echo; echo "THE AI PROGRAM COULD NOT BE FETCHED. Copy the text above and send it to the AI assistant."; finish 1; }
echo
echo "Step 3 of 3: opening OpenExplainer with its Mac settings. The first time takes several minutes. Close its window to finish."
npm run tauri -- dev --config src-tauri/tauri.mac.conf.json
finish $?
