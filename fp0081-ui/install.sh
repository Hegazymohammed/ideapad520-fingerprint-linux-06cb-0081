#!/bin/bash
# Installs the Fingerprints app for your user. No sudo needed; login settings are not touched.
#   bash install.sh           installs or updates it
#   bash install.sh remove    removes it
[ "$(id -u)" != 0 ] || { echo "Run it as your normal user, without sudo."; exit 1; }
cd "$(dirname "$0")" || exit 1
id=org.fp0081.Fingerprints
program=$HOME/.local/bin/fp0081-ui
data=${XDG_DATA_HOME:-$HOME/.local/share}
icon=$data/icons/hicolor/scalable/apps/$id.svg
autostart=${XDG_CONFIG_HOME:-$HOME/.config}/autostart/$id.desktop

stop() { gapplication action $id quit 2>/dev/null || true; sleep 0.5; }

if [ "$1" = remove ]; then
    stop
    rm -f "$program" "$data/applications/$id.desktop" "$icon" "$autostart"
    echo "The Fingerprints app was removed. Your fingers and your login stay as they are."
    exit
fi
[ -x target/release/fp0081-ui ] || { echo "Build it first: cargo build --release"; exit 1; }
set -e
stop
install -D -m 0755 target/release/fp0081-ui "$program"
install -D -m 0644 data/$id.svg "$icon"
mkdir -p "$data/applications" "$(dirname "$autostart")"
sed "s|@PROGRAM@|\"$program\"|" data/$id.desktop > "$data/applications/$id.desktop"
# The part that shows the messages starts with your desktop.
sed "s|@PROGRAM@|\"$program\" --watch|; \$aNoDisplay=true" data/$id.desktop > "$autostart"
setsid "$program" --watch > /dev/null 2>&1 < /dev/null &
echo "OK: open the app menu and search for: Fingerprints"
