#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP_DIR="$HOME/.local/share/lumify"
BIN_DIR="$HOME/.local/bin"
DESKTOP_DIR="$HOME/.local/share/applications"
ICON_256_DIR="$HOME/.local/share/icons/hicolor/256x256/apps"
ICON_512_DIR="$HOME/.local/share/icons/hicolor/512x512/apps"

mkdir -p "$APP_DIR/data" "$BIN_DIR" "$DESKTOP_DIR" "$ICON_256_DIR" "$ICON_512_DIR"

# Atomic replace via temp file + mv avoids Linux ETXTBSY ("Text file busy") during in-app self-update.
install_atomic() {
    local src="$1"
    local dst="$2"
    local mode="${3:-}"
    local tmp="${dst}.new.$$"
    cp "$src" "$tmp"
    if [ -n "$mode" ]; then
        chmod "$mode" "$tmp"
    fi
    mv -f "$tmp" "$dst"
}

install_atomic "$SCRIPT_DIR/lumify" "$APP_DIR/lumify" 755

if [ -d "$SCRIPT_DIR/data" ]; then
    for item in "$SCRIPT_DIR/data/"*; do
        [ -e "$item" ] || continue
        base="$(basename "$item")"
        if [ -f "$item" ]; then
            if [ "$base" = "yt-dlp" ]; then
                install_atomic "$item" "$APP_DIR/data/$base" 755
            else
                install_atomic "$item" "$APP_DIR/data/$base"
            fi
        else
            rm -rf "$APP_DIR/data/$base"
            cp -r "$item" "$APP_DIR/data/$base"
        fi
    done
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
Exec=$APP_DIR/lumify %u
Icon=$ICON_512_DIR/lumify.png
Terminal=false
Type=Application
Categories=AudioVideo;Audio;Music;Player;
MimeType=x-scheme-handler/lumify;
StartupWMClass=lumify-desktop
Keywords=music;spotify;youtube;soundcloud;lofi;lumify;jam;blend;
EOF

update-desktop-database "$DESKTOP_DIR" 2>/dev/null || true
xdg-mime default lumify.desktop x-scheme-handler/lumify 2>/dev/null || true
gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" 2>/dev/null || true

echo "Lumify installed! You can launch it from your app drawer or run: $BIN_DIR/lumify"
