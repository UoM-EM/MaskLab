#!/usr/bin/env bash
# Builds MaskLab for Linux and installs it for the current user:
#   binary      ~/.local/bin/masklab
#   menu entry  ~/.local/share/applications/masklab.desktop
#   icon        ~/.local/share/icons/hicolor/<size>/apps/masklab.png
# Settings and autosaves (~/.config/masklab) and your project files are never touched.
#
# Usage (from the MaskLab folder):
#   ./install/linux.sh          build + install
#   ./install/linux.sh local    build only (target/release/masklab)
set -euo pipefail
cd "$(dirname "$0")/.."   # the MaskLab folder

if ! command -v cargo >/dev/null 2>&1; then
  echo "Rust is not installed. Install it with:"
  echo "  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
  echo "then open a new terminal and run this script again."
  exit 1
fi

cargo build --release
BIN=target/release/masklab

if [[ "${1:-}" == "local" ]]; then
  echo
  echo "Built $BIN (not installed). Run:  ./$BIN"
  exit 0
fi

if pgrep -xu "$(id -u)" masklab >/dev/null 2>&1; then
  echo
  echo "MaskLab is still running. Save your work and close it, then run this script again."
  echo "(The new version is already built; installing only takes a moment.)"
  exit 1
fi

BIN_DIR="$HOME/.local/bin"
APP_DIR="$HOME/.local/share/applications"
ICON_ROOT="$HOME/.local/share/icons/hicolor"
mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_ROOT/256x256/apps" "$ICON_ROOT/512x512/apps"
install -m 755 "$BIN" "$BIN_DIR/masklab"
install -m 644 assets/icons/icon_256.png "$ICON_ROOT/256x256/apps/masklab.png"
install -m 644 assets/icons/icon_512.png "$ICON_ROOT/512x512/apps/masklab.png"

cat > "$APP_DIR/masklab.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=MaskLab
Comment=Lithography mask layout editor (GDSII, OASIS, CIF, DXF)
Exec=$BIN_DIR/masklab %f
Icon=masklab
Terminal=false
Categories=Graphics;Engineering;Science;
StartupWMClass=masklab
DESKTOP

command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q "$ICON_ROOT" >/dev/null 2>&1 || true

echo
echo "Installed MaskLab into $BIN_DIR/masklab"
echo "Start it from your applications menu, or run:  masklab"
case ":$PATH:" in
  *":$BIN_DIR:"*) ;;
  *) echo "(Note: $BIN_DIR is not on your PATH; add it to run 'masklab' from a terminal.)" ;;
esac
