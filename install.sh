#!/bin/sh
# Install fingerprint support for the Synaptics 06cb:0081 (Lenovo IdeaPad 520-15IKB).
# Run with: sudo sh install.sh
#
# What it does:
#  1. installs the Python libraries from Debian (OpenCV, NumPy, PyUSB, cryptography, YAML)
#  2. copies the driver files to /opt/fp0081
#  3. re-pairs the sensor as root, after asking (factory reset + new pairing; keys from this laptop's DMI serial)
#  4. installs fp0081-bridge.service and tells fprintd to use it (libfprint virtual_device driver)
# It does NOT change PAM / login. Enabling fingerprint login is a separate step (pam-auth-update).
set -eu
[ "$(id -u)" = 0 ] || { echo "run with sudo"; exit 1; }

echo "This installs the older Python service and pairs the sensor again with this laptop:"
echo "  - It erases the pairing that is stored in the sensor now."
echo "  - If you also use Windows, its fingerprint login stops working until you set it up again there."
echo "  - Do not switch the laptop off while it runs."
printf 'Type PAIR to continue, or press Enter to stop: '
read -r answer || answer=
[ "$answer" = PAIR ] || { echo "Stopped. Nothing was changed."; exit 1; }

SRC=$(cd "$(dirname "$0")" && pwd)
DST=/opt/fp0081

echo "== 1/5 Debian packages"
apt-get install -y python3-opencv python3-numpy python3-usb python3-cryptography python3-yaml

echo "== 2/5 files to $DST"
systemctl stop fp0081-bridge.service 2>/dev/null || true
rm -rf "$DST"
mkdir -p "$DST/tools" "$DST/blobs_81"
for f in pv_env lib0081 matcher0081 enhance0081 fp0081_bridge factory_reset_0081 pair_0081 match_test_prep; do
    install -m 0644 "$SRC/tools/$f.py" "$DST/tools/"
done
install -m 0644 "$SRC/blobs_81/enroll_blob_6677.bin" "$SRC/blobs_81/capture_cmd_13729.bin" "$DST/blobs_81/"
cp -r "$SRC/python-validity-0081/validitysensor" "$DST/validitysensor"
find "$DST" -name __pycache__ -prune -exec rm -rf {} +
# pv_env puts <root>/python-validity-0081 on sys.path; point it at /opt/fp0081
mkdir -p "$DST/python-validity-0081" && mv "$DST/validitysensor" "$DST/python-validity-0081/"
chown -R root:root "$DST"; chmod -R go-w "$DST"
install -d -m 0700 /var/lib/fp0081 /var/lib/fp0081/pv /var/log/fp0081

ENVS="PYTHON_VALIDITY_DATA_DIR=/var/lib/fp0081/pv/ FP0081_LOGDIR=/var/log/fp0081 FP0081_DEBUG=0"

echo "== 3/5 re-pair the sensor as root (factory reset, new key)"
systemctl stop fprintd.service 2>/dev/null || true
env $ENVS python3 "$DST/tools/factory_reset_0081.py"
sleep 5
env $ENVS python3 "$DST/tools/pair_0081.py"
sleep 3

echo "== 4/5 services"
cat > /etc/systemd/system/fp0081-bridge.service <<EOF
[Unit]
Description=Synaptics 06cb:0081 fingerprint bridge for fprintd
After=dbus.service

[Service]
Environment=PYTHON_VALIDITY_DATA_DIR=/var/lib/fp0081/pv/ FP0081_LOGDIR=/var/log/fp0081 FP0081_DEBUG=0
ExecStart=/usr/bin/python3 -I $DST/tools/fp0081_bridge.py --socket /run/fprintd-0081/sock --state /var/lib/fp0081 --fprint-dir /var/lib/fprint
Restart=on-failure
RestartSec=3
UMask=0077
# The same limits as for the Rust service (fp0081d.service).
CapabilityBoundingSet=
NoNewPrivileges=true
ProtectSystem=strict
ReadWritePaths=/var/lib/fp0081 /var/log/fp0081
ProtectHome=true
PrivateTmp=true
DevicePolicy=closed
DeviceAllow=char-usb_device rw
ProtectClock=true
ProtectHostname=true
ProtectKernelLogs=true
ProtectKernelModules=true
ProtectKernelTunables=true
ProtectControlGroups=true
ProtectProc=invisible
RestrictNamespaces=true
RestrictRealtime=true
RestrictSUIDSGID=true
LockPersonality=true
MemoryDenyWriteExecute=true
SystemCallArchitectures=native
SystemCallFilter=@system-service
SystemCallFilter=~@privileged @resources
SystemCallErrorNumber=EPERM
RestrictAddressFamilies=AF_UNIX AF_NETLINK
IPAddressDeny=any
LimitCORE=0
InaccessiblePaths=-/etc/shadow -/etc/shadow- -/etc/gshadow -/etc/gshadow- -/etc/ssh -/etc/NetworkManager
InaccessiblePaths=-/etc/ssl/private -/var/backups -/boot -/srv -/mnt -/media
KeyringMode=private

[Install]
WantedBy=multi-user.target
EOF
mkdir -p /etc/systemd/system/fprintd.service.d
cat > /etc/systemd/system/fprintd.service.d/fp0081.conf <<EOF
[Service]
# libfprint's virtual_device driver, fed by fp0081-bridge. The directory is root-only (0700):
# whoever can write to this socket can report a scan.
Environment=FP_VIRTUAL_DEVICE=/run/fprintd-0081/sock
# no 'overheating' pauses: the sensor only scans while the bridge has armed it for a request
Environment=FP_VIRTUAL_DEVICE_HOT_SECONDS=-1
RuntimeDirectory=fprintd-0081
RuntimeDirectoryMode=0700
EOF
systemctl daemon-reload
systemctl enable --now fp0081-bridge.service

echo "== 5/5 check"
sleep 2
systemctl --no-pager --lines=5 status fp0081-bridge.service || true
echo
echo "Installed. Next, as your normal user (not sudo):"
echo "  fprintd-enroll -f right-index-finger"
echo "  fprintd-verify"
echo "Then turn on fingerprint login (4 tries, lock screen, resume): sudo sh settings.sh"
