#!/bin/bash
# Makes the Rust program the fingerprint service, now and after every restart. If it does not
# work, the Python service is switched on again. Login (PAM) settings are not changed.
#   sudo bash switch-to-rust.sh        go back with: sudo bash switch-to-python.sh
[ "$(id -u)" = 0 ] || { echo "Run it with sudo: sudo bash $0"; exit 1; }
cd "$(dirname "$0")" || exit 1
[ -x target/release/fp0081d ] || { echo "Build it first (without sudo): cargo build --release"; exit 1; }
# Root is about to run this program, so nobody else may be able to change it.
if [ -n "$(find . target target/release target/release/fp0081d -maxdepth 0 \( -perm -o+w -o -type l \))" ]; then
    echo "Other users can change target/release/fp0081d or its folder. Stopped."; exit 1
fi

back() {
    echo "Going back to Python..."
    bash switch-to-python.sh
    exit 1
}
trap back INT TERM HUP

program=/usr/local/libexec/fp0081d
# Writing a new file and renaming it also works while the old program is running.
install -D -o root -g root -m 0755 target/release/fp0081d $program.new && mv $program.new $program &&
    install -o root -g root -m 0644 fp0081d.service /etc/systemd/system/fp0081d.service &&
    systemctl daemon-reload || { echo "Installing failed. Nothing was switched."; exit 1; }

echo "Starting the Rust service..."
systemctl stop fp0081-bridge
systemctl restart fp0081d || back
run=$(systemctl show -p InvocationID --value fp0081d)
messages() { journalctl -o cat _SYSTEMD_INVOCATION_ID="$run" 2>/dev/null; }
for _ in {1..40}; do
    messages | grep -q "sensor works" && works=yes && break
    sleep 0.5
done
if [ -z "$works" ] || ! systemctl is-active --quiet fp0081d; then
    echo "The Rust service does not work:"
    messages | tail -5
    back
fi
systemctl disable fp0081-bridge 2>/dev/null
systemctl enable fp0081d 2>/dev/null || back
messages | sed 's/^/  [Rust] /'
echo "OK: the Rust service is running and starts with the laptop."
echo "To go back to Python: sudo bash $PWD/switch-to-python.sh"
