#!/bin/bash
# Tries the Rust fingerprint service. The normal service is stopped meanwhile and always started
# again at the end. Login settings are not changed.
#   sudo bash try-service.sh          a guided test in this one terminal
#   sudo bash try-service.sh fingers  checks carefully that your other fingers are refused
#   sudo bash try-service.sh left2    checks only the left hand, finger 2, five times
#   sudo bash try-service.sh login    tries sudo, and adds, tries and deletes a second finger
#   sudo bash try-service.sh open     only runs the service, until Ctrl+C
[ "$(id -u)" = 0 ] || { echo "Run it with sudo: sudo bash $0"; exit 1; }
cd "$(dirname "$0")" || exit 1
[ -x target/release/fp0081d ] || { echo "Build it first (without sudo): cargo build --release"; exit 1; }
# Root is about to run this program, so nobody else may be able to change it.
if [ -n "$(find . target target/release target/release/fp0081d -maxdepth 0 \( -perm -o+w -o -type l \))" ]; then
    echo "Other users can change target/release/fp0081d or its folder. Stopped."; exit 1
fi
user=${SUDO_USER:-root}

# A copy that only root can change, so that it stays the same during the test.
program=/usr/local/libexec/fp0081d-test
state=/var/lib/fp0081
# The service to start again at the end: Rust (fp0081d) or Python (fp0081-bridge).
before=fp0081-bridge
systemctl is-active --quiet fp0081d && before=fp0081d
copied=
service=
added=
verify=(fprintd-verify)
new=left-index-finger
finish() {
    [ -n "$added" ] && fprintd-delete "$user" -f $new >/dev/null 2>&1 && echo "The test finger was deleted again."
    [ -n "$service" ] && kill "$service" 2>/dev/null && wait "$service" 2>/dev/null
    # The Rust service replaced the saved pictures, but Python needs them. Put them back.
    [ -n "$copied" ] && rm -rf "$state/templates" && mv "$backup" "$state/templates"
    rm -f $program
    systemctl start "$before" && echo "The normal service ($before) is running again."
}
trap finish EXIT
trap 'echo; echo "Ending the test..."; [ -n "$service" ] && exit 1' INT TERM HUP
install -D -o root -g root -m 0755 target/release/fp0081d $program || exit 1
systemctl stop "$before" || exit 1
if [ $before = fp0081-bridge ] && [ -d "$state/templates" ]; then
    # Not the name "templates-before-rust": the service deletes that one.
    backup=$state/templates-during-test
    [ ! -e "$backup" ] || { echo "$backup exists already, from a test that was cut off. Please look at it first."; exit 1; }
    cp -a "$state/templates" "$backup" || { rm -rf "$backup"; echo "Copying the fingerprints failed."; exit 1; }
    copied=yes
fi

if [ "$1" = open ]; then
    echo "Normal service stopped. Starting the Rust service; press Ctrl+C to end the test."
    $program run
    exit
fi

$program run 2> >(sed -u 's/^/      [Rust] /' >&2) &
service=$!
sleep 4
kill -0 "$service" 2>/dev/null || { echo "The Rust service did not start."; exit 1; }

passed=0
total=0
# try <what to do> <expected result>
try() {
    total=$((total + 1))
    echo
    echo ">>> Test $total: $1 (you have 30 seconds)"
    result=$(timeout 30 "${verify[@]}" "$user" 2>&1 | grep -o 'verify-[a-z-]*' | tail -1)
    if [ "$result" = "$2" ]; then
        passed=$((passed + 1))
        echo "    OK: $result"
    else
        echo "    NOT as expected: ${result:-no answer} (expected $2)"
    fi
    sleep 1.5
}
if [ "$1" = fingers ] || [ "$1" = left2 ] || [ "$1" = login ]; then
    echo
    echo "Count the fingers of each hand from the thumb:"
    echo "  1 = thumb (short and thick), 2 = the finger you point with, 3 = the longest,"
    echo "  4 = the ring finger, 5 = the smallest"
    # ask <finger> <expected result>
    ask() {
        echo
        read -r -p "Next: $1. Press Enter when it is ready... " _ </dev/tty
        try "touch with $1" "$2"
    }
    # check <what> <command...>
    check() {
        total=$((total + 1))
        if "${@:2}"; then passed=$((passed + 1)); echo "    OK: $1"; else echo "    NOT as expected: $1"; fi
    }
    enrolled() { fprintd-list "$user" 2>/dev/null | grep -q -- "$1"; }
    if [ "$1" = login ]; then
        [ "$user" != root ] || { echo "Start it with sudo from your normal user."; exit 1; }
        if enrolled $new; then echo "$new is already enrolled, so this test would delete it. Stopped."; exit 1; fi
        echo
        echo ">>> sudo: touch with RIGHT hand, finger 2. Do not type a password."
        check "sudo" timeout --foreground 60 runuser -u "$user" -- sudo -k true
        sleep 1.5
        echo
        echo ">>> Adding LEFT hand, finger 2. Touch, lift for a second, touch again, until it ends."
        read -r -p "Press Enter when the LEFT finger is ready... " _ </dev/tty
        added=yes
        check "finger added" timeout --foreground 120 fprintd-enroll -f $new "$user"
        sleep 3
        verify=(fprintd-verify -f $new)
        ask "LEFT hand, finger 2 (the new finger)" verify-match
        verify=(fprintd-verify -f right-index-finger)
        ask "RIGHT hand, finger 2 (your login finger)" verify-match
        ask "RIGHT hand, finger 3 (not enrolled)" verify-no-match
        echo
        check "new finger deleted" fprintd-delete "$user" -f $new
        enrolled $new || added=
        check "login finger still enrolled" enrolled right-index-finger
        echo
        echo "RESULT: $passed of $total tests passed."
        exit
    fi
    if [ "$1" = left2 ]; then
        for n in 1 2 3 4 5; do
            ask "LEFT hand, finger 2 (touch $n of 5)" verify-no-match
        done
        echo
        echo "RESULT: $passed of $total tests passed."
        exit
    fi
    for finger in "LEFT hand, finger 1" "LEFT hand, finger 2" "LEFT hand, finger 3" \
        "RIGHT hand, finger 1" "RIGHT hand, finger 3" "RIGHT hand, finger 4"; do
        ask "$finger" verify-no-match
    done
    ask "RIGHT hand, finger 2 (your login finger)" verify-match
    ask "RIGHT hand, finger 2 again" verify-match
    echo
    echo "RESULT: $passed of $total tests passed."
    exit
fi
try "touch with your RIGHT INDEX finger" verify-match
try "lift it and touch again with your RIGHT INDEX finger" verify-match
try "touch with a DIFFERENT finger" verify-no-match
echo
echo "Now the sensor rests for 40 seconds. Please do not touch it."
sleep 40
try "touch with your RIGHT INDEX finger" verify-match
echo
echo "RESULT: $passed of $total tests passed."
