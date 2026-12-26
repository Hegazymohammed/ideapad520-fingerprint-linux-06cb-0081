#!/bin/bash
# Tests the Rust program on the real sensor: stops the fingerprint service, runs one test, and
# always starts the service again. Run as your normal user:
#   bash test-sensor.sh            reads the version and partitions (milestone 1)
#   bash test-sensor.sh capture    takes pictures of one touch (milestone 5)
test=${1:-info}
case $test in info | capture) ;; *) echo "usage: bash test-sensor.sh [info|capture]"; exit 2 ;; esac
cd "$(dirname "$0")" || exit 1
[ -x target/release/fp0081d ] || { echo "Build it first: cargo build --release"; exit 1; }
echo "sudo may ask for your finger or password."
before=fp0081-bridge
systemctl is-active --quiet fp0081d && before=fp0081d
sudo systemctl stop $before || exit 1
trap 'sudo systemctl start $before && echo "Fingerprint service started again."' EXIT
if [ "$test" = capture ]; then
    # Root is needed to read the laptop's serial number, which is part of the pairing key.
    sudo target/release/fp0081d capture
else
    target/release/fp0081d info
fi
