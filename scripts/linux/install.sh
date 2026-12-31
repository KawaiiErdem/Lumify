#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP_DIR="$HOME/.local/share/lumify"
BIN_DIR="$HOME/.local/bin"
DESKTOP_DIR="$HOME/.local/share/applications"
ICON_256_DIR="$HOME/.local/share/icons/hicolor/256x256/apps"
ICON_512_DIR="$HOME/.local/share/icons/hicolor/512x512/apps"

mkdir -p "$APP_DIR/data" "$BIN_DIR" "$DESKTOP_DIR" "$ICON_256_DIR" "$ICON_512_DIR"

cp "$SCRIPT_DIR/lumify" "$APP_DIR/lumify"
chmod +x "$APP_DIR/lumify"

if [ -d "$SCRIPT_DIR/data" ]; then
    cp -r "$SCRIPT_DIR/data/"* "$APP_DIR/data/"
    if [ -f "$APP_DIR/data/yt-dlp" ]; then
        chmod +x "$APP_DIR/data/yt-dlp"
    fi
fi

ln -sf "$APP_DIR/lumify" "$BIN_DIR/lumify"

if [ -f "$APP_DIR/data/lumify-icon.png" ]; then
    cp "$APP_DIR/data/lumify-icon.png" "$ICON_512_DIR/lumify.png"
    cp "$APP_DIR/data/lumify-icon.png" "$ICON_256_DIR/lumify.png"
fi

cat > "$DESKTOP_DIR/lumify.desktop" <<EOF
[Desktop Entry]
Name=Lumify
Comment=Pure Rust desktop music streaming & experience app (by Lumi Studio)
Exec=$APP_DIR/lumify
Icon=$ICON_512_DIR/lumify.png
Terminal=false
Type=Application
Categories=AudioVideo;Audio;Music;Player;
StartupWMClass=lumify-desktop
Keywords=music;spotify;youtube;soundcloud;lofi;lumify;
EOF

update-desktop-database "$DESKTOP_DIR" 2>/dev/null || true
gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" 2>/dev/null || true

echo "Lumify installed! You can launch it from your app drawer or run: $BIN_DIR/lumify"
