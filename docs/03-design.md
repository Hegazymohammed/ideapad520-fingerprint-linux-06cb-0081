# Phase 3: Design

## 1. Options

| | libfprint driver in C | **Userspace service in Rust** | Kernel module |
|---|---|---|---|
| Fits the matcher we need | Poorly. libfprint's image drivers use a minutiae matcher that fails on these images; we would add our own matcher inside libfprint | Yes | No |
| Changes system packages | Yes. Debian's libfprint must be replaced by our build, and an update can undo it | No | Yes, and it must be rebuilt for kernels |
| If it crashes | Takes fprintd down | Only our service; password still works | Can crash the laptop |
| Memory safety | Manual, as root, on data from USB | Checked by the compiler | Manual, in the kernel |
| Shown in GNOME as a real device | Yes | No, "Virtual device for debugging" | No |
| Could go upstream | Possibly, but the signed blobs and matcher are obstacles | No | No |

**Recommendation: the Rust service.** It replaces only our own code, keeps the fprintd connection that
already works, and can run or be removed without touching system packages.

A kernel module has no benefit: USB access from userspace already does everything needed.

The cost: we keep depending on libfprint's `virtual_device`, which is a debugging driver. One weakness
stays because of it (section 6).

## 2. How it fits

Only the service changes. It uses the same socket, and `/var/lib/fprint` stays with fprintd.

```
PAM -> fprintd -> libfprint virtual_device <-- socket -- fp0081d (Rust, new) -- USB -- sensor
```

- **PAM:** unchanged.
- **Knowing when a finger is needed:** listen for fprintd's D-Bus property change instead of polling
  (fixes B9). fprintd sets this property through its generated D-Bus code, so a change signal is
  expected; milestone 6 confirms it first.
- **USB permissions:** the service runs as root, so no udev rule is needed. The `plugdev` rule from
  development is only for tests and should be reviewed at release.

## 3. Structure

New folder `fp0081d/`. The Python code stays unchanged as the reference.

| Module | Job | Needs the sensor? |
|---|---|---|
| `usb` | Open, write, read, timeouts | yes |
| `command` | Fixed list of allowed commands (S1) | no |
| `secure` | Handshake and encrypted records | no (tested with a fake device) |
| `pairing` | Reads the pairing blocks, derives the key | no |
| `frame` | Checks and unpacks frames | no |
| `sensor` | Session and capture steps | yes |
| `image` | Image clean-up | no |
| `matcher` | SIFT, RANSAC, score | no |
| `templates` | Loads, saves and removes templates | no |
| `fprintd` | D-Bus signal and the socket | no |
| `main` | Service loop, signals | yes |

`usb` sits behind a trait, so everything above it can be tested with a fake device.

**Libraries**

| Need | Choice |
|---|---|
| USB | `rusb` (libusb) |
| Crypto | RustCrypto: `p256`, `aes`, `cbc`, `hmac`, `sha2`; `zeroize` to clear keys |
| D-Bus | `zbus` |
| SIFT, RANSAC | Debian's OpenCV 4.10, through a small C++ file of our own with one or two functions |

Keeping OpenCV is deliberate: the threshold of 25 was tuned on its scores. A different SIFT would need
new tuning and much more finger data. This is the only `unsafe` code.

It needs two build packages, `libopencv-features2d-dev` and `libopencv-calib3d-dev`. The matching OpenCV
libraries are already installed.

## 4. Behaviour that changes on purpose

| Problem | New behaviour |
|---|---|
| B1 formatting on open | Impossible: the commands are not in the program |
| B2 images on disk | Unknown touches stay in memory. They are saved only once fprintd has stored that id, which means enrollment finished. If the service stops during enrollment, enroll again |
| B3 secrets in logs | Secret types cannot be printed |
| B5 fallback key | Error instead |
| B11 short key coordinate | Always 32 bytes. This differs from Python in about 0.8% of handshakes |
| B12 finger left on the sensor | Waits for it to be lifted before the next scan |
| B14 unchecked data | Lengths, row numbers, padding and MACs are checked |
| B15 stop | On SIGTERM: stop capture, reboot the sensor, exit |
| Slow opening (P3) | The sensor is already rebooted when a session closes, so the second reboot at the next open is skipped. It is only done at service start or after an error |
| Waiting for 4 frames (P4) | Each frame is matched as it arrives; a match is accepted at once. A non-match is decided only after the last frame |
| Late notice (P5) | D-Bus signal instead of polling |
| Slow first touch (P6) | Enrolled images are prepared when the service starts |

**Check before enabling early accept:** up to four tries per touch give a wrong finger more chances. All
four frames of touches from different fingers must be tested, with labels we trust. The present logs
cannot show this. If the result is not clean, frames 2-4 only, or a higher threshold, will be used.

**Result (milestone 6, saved logs):** 91 of 133 logged touches match the enrolled index finger in some
picture; the last picture alone matches in 73. Those 91 touches scored at most 5 against the pinky, the
same for all four pictures. 38 touches of unknown fingers scored at most 20 against the index. Early
accept is therefore used for all four pictures, with the threshold still at 25. Limit: only two fingers
of one person could be compared with certainty.

**Known limits after milestone 6**

- A second touch within 0.6 s of lifting the finger is taken for the same touch and ignored.
- Deleted fingerprints are looked for every 30 s, because fprintd sends no signal for it. This is a small
  exception to P2 ("no polling while idle").
- The sensor does not number its answers, so an old encrypted answer is accepted again within the same
  connection. This is how the sensor works and cannot be fixed on the computer. Someone needs access to the
  USB wires for it. From 1.4.0 the connection is closed 5 s after the last request, and a new one has new keys.

**Errors** have types: device lost, wrong pairing, protocol error, sensor status, timeout. Lost devices
are reopened with growing delays. A wrong pairing stops the service with a clear message instead of
retrying for ever.

## 5. Graphical part

GNOME 48 already has a fingerprint setup page (Settings > Users) and fingerprint support on the lock
and login screens. Those stay as they are. No ordinary program can draw on the lock screen.

New program `fp0081-ui`: GTK 4 and libadwaita, in Rust, run as the normal user.

| Part | What it does | Uses |
|---|---|---|
| Pop-up | Appears when a finger is needed; shows matched / not recognised | fprintd signals |
| Setup window | Add, test and delete fingers, with progress | the same fprintd methods as `fprintd-enroll`, `-verify`, `-delete` |

- **It only displays.** Closing or faking the pop-up cannot approve anything; fprintd and PAM decide.
- **Pop-up placement:** on Wayland an ordinary window cannot choose its position or force itself on top.
  First version: a normal small window. If that is not good enough, a small GNOME Shell extension can
  place it properly, but it may need changes at each GNOME release.
- The pop-up cannot reliably say *which* program is asking, because fprintd does not publish it.
- To check first: whether result signals reach a program that did not start the request. If they do not,
  the pop-up shows only "waiting" and then closes.
- Build packages: `libgtk-4-dev`, `libadwaita-1-dev`. The libraries themselves are already installed.

**Result (milestones 9 and 10, tested in a separate headless GNOME with the real fprintd and made-up
fingers):**

- fprintd announces results to every program, so the message can show them. It announces the start of a
  check but not of an enrollment, which is how the two are told apart.
- When a program gives up, fprintd sends `finger-needed: false` first and then still `verify-no-match`.
  That is not a wrong finger and is ignored.
- A pop-up *window* took the keyboard away from the terminal, so letters of a password could be lost.
  The app therefore uses a GNOME notification. It stays on top and never takes the keyboard.

## 6. Risks

| Risk | Answer |
|---|---|
| Login breaks | PAM is not touched, so the password keeps working. Keep the Python service installed until testing is done; switch back with one command |
| Damage to the sensor | No flash-writing commands exist in the program. Signed blobs are sent unchanged, in the recorded order |
| Small encryption differences make the handshake fail | Compare each step with the Python code offline before using the sensor |
| Scores differ from Python | Compare on the 51 saved touches before live use (F5) |
| Two programs use the sensor at once | The systemd units conflict with each other, so only one runs |
| B7, enrollment stuck after a poor first touch | Cannot be fully fixed: the service cannot tell enrolling from verifying. Cancel and start again. Rejecting poor first images reduces it |
| B8, late `SCAN` | Checked again right before sending, which makes the window smaller but does not remove it. Only a real libfprint driver would |
| Debian changes `virtual_device` | Same risk as today; the password still works |

## 7. Milestones

Each one builds without warnings and is tested before the next.

| # | Milestone | Test | Sensor? |
|---|---|---|---|
| 1 | Open the device; read ROM info (`01`) and the partition list (`3e`) | Same values as Python | **yes**, read-only commands |
| 2 | Frame parser and image clean-up | Synthetic frames; saved captures against Python | no |
| 3 | Matcher | F5 on all saved touches | no |
| 4 | Pairing blocks, handshake, records | Fake device; same results as Python for fixed random values | no |
| 5 | Real session and one capture | Session opens; image passes the quality check | **yes**, with `sudo` (serial number) |
| 6 | fprintd connection and templates | Test copy of the socket and folders | no |
| 7 | Full service, run by hand | Enroll and verify with your finger | **yes** |
| 8 | systemd unit, switch and switch back | Suspend, restart, lock screen | **yes** |
| 9 | Pop-up | `sudo` in a terminal: waiting, matched, not recognised | **yes** |
| 10 | Setup window | Add, test and delete a finger | **yes** |

The Python service must be stopped while a step marked **yes** runs.
Opening a session reboots the sensor, as the Python service already does; nothing is written to flash.

## Milestone 7: results on the real sensor (2026-12-26)

Run by hand with `fp0081d/try-service.sh`, with the real fprintd and the user's fingers. 25 is enough
to be accepted.

- Not enrolled: 11 touches with 6 different fingers, all refused, highest score 4.
- Login finger: recognised in every touch that gave usable pictures, scores 26 to 62.
- `sudo` with a finger worked. Enrolling a second finger, using it, and deleting it worked.
- Sensor ready about 0.57 s after a rest (goal: 0.5 s). Decision 0.05 to 0.27 s after the first
  picture. Memory 36 MB.
- Some touches gave only weak pictures, and the user had to touch again.

Earlier runs seemed to accept wrong fingers. The user confirmed that the login finger had been used
in those touches, so they are not counted as wrong-finger tests.

Not tested yet: start at boot, suspend, restart, lock screen and login screen (milestone 8).
