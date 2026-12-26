# Phase 5: Testing

## Automatic tests (no sensor needed)

| Command | What it checks |
|---|---|
| `cd fp0081d && cargo test` | protocol, encryption, pictures, matcher, templates, service (63 tests, and 5 more that need the sensor or private data) |
| `cd fp0081d && cargo build --release --examples && python3 tests/test_with_fprintd.py` | the whole service with the real fprintd on a private D-Bus, with made-up fingers |
| `cd fp0081-ui && cargo test` | finger names, fprintd's signals, which message is shown (10 tests) |
| `cargo clippy --all-targets -- -D warnings` in both folders | no warnings |

The test data is invented. It contains no real fingerprints, keys or serial numbers.

The Rust code was also compared with the Python version on private recordings: pictures, scores, key
derivation and the encrypted session were identical. Those recordings are not published.

## Milestone 7: by hand on the real sensor (2026-12-26, passed)

Results are in `03-design.md`. The guided tests can be repeated with `sudo bash fp0081d/try-service.sh`
and the options `fingers`, `left2` and `login`.

## Milestone 8: Rust as the real service

Switch: `sudo bash fp0081d/switch-to-rust.sh`. Go back: `sudo bash fp0081d/switch-to-python.sh`.
The switch goes back to Python by itself if the sensor does not work within about 20 seconds.
Login (PAM) settings are not changed, and the password always works.

### Tested without the sensor

- The service file's system call, network and file limits: the test with the real fprintd passes with
  them, and the USB library still finds the sensor. Not covered: the limits that only root's systemd
  can apply (device list, no capabilities).
- Both switch scripts with stand-ins for `systemctl` and `journalctl`: normal, no sensor, start fails,
  switch twice, switch back.

### Tests with your finger

| # | Test | Good result | Done |
|---|---|---|---|
| 1 | `switch-to-rust.sh` | "OK: the Rust service is running" | yes |
| 2 | `sudo -k; sudo echo "It works"`, login finger | It works | yes |
| 3 | Lock the screen (Super+L), login finger | unlocks | yes |
| 4 | Lock the screen, a finger that is not enrolled | stays locked | yes |
| 5 | Lock the screen, password | unlocks | |
| 6 | Suspend, wake up, login finger | unlocks | yes |
| 7 | Restart, log in with the finger | desktop opens | yes |
| 8 | `switch-to-python.sh`, then test 2, then switch to Rust again | both work | |

Tests 3, 4, 6 and 7 were done with the Debian package 1.1.0, as reported by the author. Rows without
"yes" have not been recorded yet.

## Milestones 9 and 10: the Fingerprints app

Tested in a separate headless GNOME 48 with the real fprintd and made-up fingers: add, progress, cancel,
test (match and no match), delete, all messages, a program that is stopped, typing while a message is
shown, install and remove.

Not tested yet: polkit's password question and that messages stay hidden on the lock screen. The app has
been installed on the author's laptop, but its results with the real sensor are not recorded yet.

## Debian packages 1.1.0

Tested in an isolated system with the real `dpkg` and stand-ins for systemd, the sensor and the pairing
tools: install, setup (no sensor, sensor error, pairing refused, pairing accepted, service fails), update
from an older version, replacing a hand-made installation, remove and purge. `apt` finds all needed
packages on Debian 13.

On the author's laptop (2026-12-26): both packages installed with `apt`, and `fp0081-setup` replaced the
hand-made installation. The sensor was already paired, the enrolled fingers were kept, and the service runs.

Not tested yet: pairing with the packaged tools.
