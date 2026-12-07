#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

NO_BUILD=0
if [[ "${1:-}" == "--no-build" ]]; then
  NO_BUILD=1
fi

if [[ "$NO_BUILD" -eq 0 ]]; then
  echo "==> Building release binary (idea-space)..."
  cargo build --release -p pm_ui --locked
fi

BIN_SRC="$ROOT_DIR/target/release/idea-space"
if [[ ! -x "$BIN_SRC" ]]; then
  echo "error: release binary not found at $BIN_SRC"
  exit 1
fi

BIN_DEST="$HOME/.local/bin/idea-space"
ICON_PNG_DEST="$HOME/.local/share/icons/hicolor/256x256/apps/idea-space.png"
ICON_SVG_DEST="$HOME/.local/share/icons/hicolor/scalable/apps/idea-space.svg"
DESKTOP_DEST="$HOME/.local/share/applications/idea-space.desktop"

# Clean up legacy 'idea' desktop/icon names that collide with IntelliJ IDEA in icon themes
rm -f \
  "$HOME/.local/bin/idea" \
  "$HOME/.local/share/applications/idea.desktop" \
  "$HOME/.local/share/icons/hicolor/256x256/apps/idea.png" \
  "$HOME/.local/share/icons/hicolor/scalable/apps/idea.svg"

install -Dm755 "$BIN_SRC" "$BIN_DEST"
install -Dm644 "$ROOT_DIR/crates/pm_ui/assets/icon.png" "$ICON_PNG_DEST"
install -Dm644 "$ROOT_DIR/crates/pm_ui/assets/icon.svg" "$ICON_SVG_DEST"

mkdir -p "$(dirname "$DESKTOP_DEST")"
cat > "$DESKTOP_DEST" <<EOF
[Desktop Entry]
Type=Application
Name=Idea
Name[uk]=Ідея
Name[pl]=Idea
Name[de]=Idea
Name[es]=Idea
GenericName=Project Architect
GenericName[uk]=Архітектор проєктів
Comment=Calm local-first space to grow raw ideas into shipped releases
Comment[uk]=Спокійний локальний простір для перетворення сирих ідей на живі релізи
Exec=$BIN_DEST
Icon=idea-space
Terminal=false
Categories=Development;Utility;
Keywords=idea;project;architecture;planning;notes;ідея;проєкт;
StartupWMClass=idea-space
StartupNotify=true
EOF

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$HOME/.local/share/applications" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" >/dev/null 2>&1 || true
fi

echo "==> Installed Idea (idea-space) successfully!"
echo "    Binary:  $BIN_DEST"
echo "    Icon:    $ICON_PNG_DEST"
echo "    Desktop: $DESKTOP_DEST"
