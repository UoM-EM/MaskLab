#!/usr/bin/env bash
# Builds MaskLab.app for macOS and installs it into the Applications folder,
# replacing any older version there.
#
# Usage (from the MaskLab folder):
#   ./install/macos.sh             build for this Mac and install into /Applications
#   ./install/macos.sh universal   one app for both Apple Silicon and Intel Macs, installed
#   ./install/macos.sh local       build only, leave MaskLab.app in the MaskLab folder
#
# Settings, recent files and autosaves live in ~/Library/Application Support/MaskLab,
# so replacing the app never touches them.
set -euo pipefail
cd "$(dirname "$0")/.."   # the MaskLab folder

if ! command -v cargo >/dev/null 2>&1; then
  echo "Rust is not installed. Install it with:"
  echo "  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
  echo "then open a new terminal and run this script again."
  exit 1
fi

MODE="install"
ARCH="native"
for arg in "$@"; do
  case "$arg" in
    universal) ARCH="universal" ;;
    local) MODE="local" ;;
    *) echo "Unknown option: $arg  (use: universal, local)"; exit 1 ;;
  esac
done

VERSION=$(grep '^version' Cargo.toml | head -1 | cut -d '"' -f2)

if [[ "$ARCH" == "universal" ]]; then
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

# Assemble the bundle (inside target/ when installing, so this folder stays tidy)
if [[ "$MODE" == "install" ]]; then
  APP="target/MaskLab.app"
else
  APP="MaskLab.app"
fi
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/masklab"
if command -v iconutil >/dev/null 2>&1; then
  iconutil -c icns assets/icons/MaskLab.iconset -o "$APP/Contents/Resources/MaskLab.icns"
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

if [[ "$MODE" == "local" ]]; then
  touch "$APP"
  echo
  echo "Built $APP (not installed). Run:  open $APP"
  exit 0
fi

# Don't replace the app while it is running (it might have unsaved work).
if pgrep -xq masklab; then
  echo
  echo "MaskLab is still running. Save your work and quit it (Cmd+Q), then run this script again."
  echo "(The new version is built; installing only takes a moment.)"
  exit 1
fi

# Install into /Applications, or ~/Applications if /Applications isn't writable.
DEST_DIR="/Applications"
if [[ ! -w "$DEST_DIR" ]]; then
  DEST_DIR="$HOME/Applications"
  mkdir -p "$DEST_DIR"
fi
DEST="$DEST_DIR/MaskLab.app"
rm -rf "$DEST"
cp -R "$APP" "$DEST"
touch "$DEST"   # make Finder/Dock pick up the new icon

echo
echo "Installed MaskLab ${VERSION} into $DEST"
echo "Open it from Launchpad / Spotlight, or run:  open \"$DEST\""
