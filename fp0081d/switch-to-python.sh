#!/bin/bash
# Goes back to the Python fingerprint service, now and after every restart.
#   sudo bash switch-to-python.sh
# The Rust service (from 1.3.0) saves no pictures, and Python needs them: add your fingers again.
[ "$(id -u)" = 0 ] || { echo "Run it with sudo: sudo bash $0"; exit 1; }
systemctl disable --now fp0081d 2>/dev/null
if systemctl enable --now fp0081-bridge && sleep 2 && systemctl is-active --quiet fp0081-bridge; then
    echo "OK: the Python service is running and starts with the laptop."
    echo "Fingers that the Rust service has used must be added again. Your password still works."
else
    echo "The Python service did not start. Your password still works. Details: journalctl -u fp0081-bridge"
    exit 1
fi
