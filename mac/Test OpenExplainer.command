#!/bin/bash
# Double-click in the Finder to run every test of OpenExplainer on this Mac: the TypeScript tests, the app shell's tests and the capture
# helper's tests. Nothing in any project is changed. Needs Apple's command line tools, Node.js and Rust; it says how to get each one if missing.
cd "$(dirname "$0")/.." || exit 1
finish() { echo; read -n 1 -s -r -p "Press any key to close this window."; echo; exit "$1"; }
echo "OpenExplainer (OpenStage Capture on a Mac): run all the tests. Leave the mouse and keyboard alone for a few minutes."
echo
if ! xcode-select -p >/dev/null 2>&1; then
  echo "Apple's command line tools are not installed. A window will ask to install them: say Install, wait for it to finish, then double-click this again."
  xcode-select --install >/dev/null 2>&1
  finish 1
fi
command -v node >/dev/null 2>&1 || { echo "Node.js is not installed. Get the macOS installer from nodejs.org, then double-click this again."; finish 1; }
[ -x "$HOME/.cargo/bin/cargo" ] && export PATH="$HOME/.cargo/bin:$PATH"
command -v cargo >/dev/null 2>&1 || { echo "Rust is not installed. Get it from rustup.rs (it shows one line to paste in Terminal), then double-click this again."; finish 1; }
failed=""
echo "Step 1 of 4: getting what the tests need."
npm install >/dev/null || failed="$failed getting-ready"
echo "Step 2 of 4: the TypeScript tests."
npm run typecheck || failed="$failed typecheck"
npm test || failed="$failed typescript"
echo
echo "Step 3 of 4: the capture helper's tests, then building it for the app's tests."
cargo test --manifest-path capture-helper/Cargo.toml || failed="$failed helper"
cargo build --release --manifest-path capture-helper/Cargo.toml && cp capture-helper/target/release/openexplainer-capture src-tauri/mac/openexplainer-capture-aarch64-apple-darwin || failed="$failed helper-build"
[ -d src-tauri/runtime/llama-mac ] || node tools/get-ai-runtime.mjs --mac-arm64 || failed="$failed ai-program"
echo
echo "Step 4 of 4: the app shell's tests, with its Mac settings (the first time builds it, which takes several minutes)."
(cd src-tauri && TAURI_CONFIG="$(cat tauri.mac.conf.json)" cargo test) || failed="$failed shell"
echo
if [ -n "$failed" ]; then
  echo "SOME TESTS FAILED:$failed. Copy the text above and send it to the AI assistant."
  finish 1
fi
echo "ALL GOOD. Every test passed on this Mac."
finish 0
