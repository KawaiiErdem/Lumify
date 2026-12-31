#!/usr/bin/env bash
set -euo pipefail

rm -rf "$HOME/.local/share/lumify"
rm -f "$HOME/.local/bin/lumify"
rm -f "$HOME/.local/share/applications/lumify.desktop"
rm -f "$HOME/.local/share/icons/hicolor/256x256/apps/lumify.png"
rm -f "$HOME/.local/share/icons/hicolor/512x512/apps/lumify.png"

update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" 2>/dev/null || true

echo "Lumify uninstalled."
