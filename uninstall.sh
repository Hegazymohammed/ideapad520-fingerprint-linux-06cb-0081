#!/bin/sh
# Remove the 06cb:0081 fingerprint setup. Run with: sudo sh uninstall.sh
# Turns fingerprint login off first, so the password-only login is back before anything else is removed.
# Enrolled fingerprints in fprintd (/var/lib/fprint) are left alone; delete them with `fprintd-delete $USER`.
set -u
[ "$(id -u)" = 0 ] || { echo "run with sudo"; exit 1; }

echo "== fingerprint login off (password only)"
pam-auth-update --disable fprintd-0081 2>/dev/null || true
pam-auth-update --disable fprintd 2>/dev/null || true
rm -f /usr/share/pam-configs/fprintd-0081
F=/etc/pam.d/gdm-fingerprint
[ -f "$F.bak-fp0081" ] && mv "$F.bak-fp0081" "$F"

echo "== services"
systemctl disable --now fp0081-bridge.service 2>/dev/null || true
systemctl disable --now fp0081d.service 2>/dev/null || true
rm -f /etc/systemd/system/fp0081-bridge.service /etc/systemd/system/fp0081d.service
rm -f /usr/local/libexec/fp0081d
rm -f /etc/systemd/system/fprintd.service.d/fp0081.conf
rmdir /etc/systemd/system/fprintd.service.d 2>/dev/null || true
rm -f /usr/lib/systemd/system-sleep/fp0081-bridge
systemctl daemon-reload
systemctl restart fprintd.service 2>/dev/null || true

echo "== files"
rm -rf /opt/fp0081 /var/lib/fp0081 /var/log/fp0081
echo "Removed. The sensor keeps its Linux pairing; that is harmless."
