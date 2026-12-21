#!/usr/bin/env bash
# Builds MaskLab.app for macOS (Apple Silicon and/or Intel).
# Usage:  ./build_mac.sh            -> app for this Mac's architecture
#         ./build_mac.sh universal  -> one app that runs on both Apple Silicon and Intel Macs
set -euo pipefail
cd "$(dirname "$0")"

if ! command -v cargo >/dev/null 2>&1; then
  echo "Rust is not installed. Install it with:"
  echo "  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
  echo "then open a new terminal and run this script again."
  exit 1
fi

APP="MaskLab.app"
VERSION=$(grep '^version' Cargo.toml | head -1 | cut -d '"' -f2)

if [[ "${1:-}" == "universal" ]]; then
  rustup target add aarch64-apple-darwin x86_64-apple-darwin
  cargo build --release --target aarch64-apple-darwin
  cargo build --release --target x86_64-apple-darwin
  BIN=target/masklab-universal
  lipo -create -output "$BIN" \
    target/aarch64-apple-darwin/release/masklab \
    target/x86_64-apple-darwin/release/masklab
else
  cargo build --release
  BIN=target/release/masklab
fi

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/masklab"
if command -v iconutil >/dev/null 2>&1; then
  iconutil -c icns assets/MaskLab.iconset -o "$APP/Contents/Resources/MaskLab.icns"
fi

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>MaskLab</string>
  <key>CFBundleDisplayName</key><string>MaskLab</string>
  <key>CFBundleIdentifier</key><string>org.masklab.editor</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleExecutable</key><string>masklab</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleIconFile</key><string>MaskLab</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

# Ad-hoc signature so macOS will run the locally built app.
codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || true

echo
# Make Finder/Dock pick up the new icon
touch "$APP"
echo "Built $APP"
echo "Drag it into /Applications, or run:  open $APP"
