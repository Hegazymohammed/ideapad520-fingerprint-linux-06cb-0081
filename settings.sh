#!/bin/sh
# Fingerprint settings for the 06cb:0081 setup. Run with: sudo sh settings.sh
#  1. sudo / terminal logins (common-auth): 4 fingerprint tries, 15 s per try, then password
#  2. GNOME lock screen, unlock after suspend, GDM login after restart: 4 tries
#  3. after suspend/hibernate: restart fp0081-bridge so it reconnects to the sensor
# The password always keeps working as the fallback.
# Undo everything: sudo sh settings.sh undo
set -eu
[ "$(id -u)" = 0 ] || { echo "run with sudo"; exit 1; }

F=/etc/pam.d/gdm-fingerprint
if [ "${1:-}" = undo ]; then
    pam-auth-update --disable fprintd-0081
    rm -f /usr/share/pam-configs/fprintd-0081 /usr/lib/systemd/system-sleep/fp0081-bridge
    [ -f "$F" ] && sed -i -E 's/^(auth[[:space:]]+required[[:space:]]+pam_fprintd\.so) max-tries=[0-9]+$/\1/' "$F"
    rm -f "$F.bak-fp0081"
    echo "Undone. sudo and terminal logins ask only for the password. For Debian's own fingerprint setting: sudo pam-auth-update"
    exit 0
fi
[ $# = 0 ] || { echo "usage: sudo sh settings.sh [undo]"; exit 1; }

echo "== 1/3 sudo and terminal logins: 4 tries"
cat > /usr/share/pam-configs/fprintd-0081 <<'EOF'
Name: Fingerprint authentication (06cb:0081, 4 tries)
Default: no
Priority: 260
Conflicts: fprint
Auth-Type: Primary
Auth:
	[success=end default=ignore]	pam_fprintd.so max-tries=4 timeout=15
EOF
# switch from Debian's stock fingerprint profile to this one (the stock file stays untouched)
pam-auth-update --disable fprintd
pam-auth-update --enable fprintd-0081
grep -n "pam_fprintd\|pam_unix" /etc/pam.d/common-auth

echo "== 2/3 lock screen and login screen: 4 tries"
# Only if the line has no own options, so that "undo" can take out exactly what we add.
if [ -f "$F" ]; then
    sed -i -E 's/^(auth[[:space:]]+required[[:space:]]+pam_fprintd\.so)[[:space:]]*$/\1 max-tries=4/' "$F"
    grep -n "^auth.*pam_fprintd" "$F" || true
fi

echo "== 3/3 reconnect the sensor after suspend"
mkdir -p /usr/lib/systemd/system-sleep
cat > /usr/lib/systemd/system-sleep/fp0081-bridge <<'EOF'
#!/bin/sh
# Restart the 06cb:0081 fingerprint bridge after resume: the USB sensor may have reset during sleep.
case "$1" in
    # try-restart: do nothing if the Rust service (fp0081d) is used instead
    post) systemctl try-restart fp0081-bridge.service ;;
esac
EOF
chmod 0755 /usr/lib/systemd/system-sleep/fp0081-bridge

echo
echo "Done. Test: lock the screen (Super+L) or suspend, then touch the sensor."
