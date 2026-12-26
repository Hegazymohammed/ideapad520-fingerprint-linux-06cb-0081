# Phase 2: Requirements

Goal: replace the Python code that runs at login (`tools/fp0081_bridge.py`, `lib0081.py`,
`matcher0081.py`, `enhance0081.py` and the parts of python-validity they use) with one small native
program. GNOME, `sudo` and fprintd must keep working as they do now.

Bug numbers (B1...) refer to `01-analysis.md`.

## Assumptions to confirm

| # | Assumption | Why it matters |
|---|---|---|
| A1 | It only has to work on this laptop | The capture command holds this sensor's calibration (B4). Other units are a later project |
| A2 | The code should be easy to read for Rust beginners | Code and comments explain more; no clever constructs |
| A3 | Pairing and factory reset stay in Python for now | They are the only parts that write to the sensor's flash |

## Functional

| # | Requirement | Met when |
|---|---|---|
| F1 | Opens the sensor using the **existing** pairing | A session opens without pairing again |
| F2 | Captures the same 112x112 image format as Python | Frame tests pass; live images pass the quality check |
| F3 | Uses the fingerprints already enrolled | Verify works without enrolling again |
| F4 | Enrolls and verifies through stock fprintd | `fprintd-enroll` and `fprintd-verify` succeed |
| F5 | Same accept/reject decisions as Python at threshold 25 | Every pair from the 51 saved touches gets the same decision; differing scores are listed |
| F6 | Recovers from suspend, a lost device and a fprintd restart | Each is tested by hand; it works again without a manual restart |
| F8 | A pop-up shows when `sudo` or an app waits for a finger, and the result | Shown for waiting, matched, not recognised, and closed when the request ends |
| F9 | A setup window: add a finger with progress, test it, delete it | Each works from the window, without a terminal |
| F7 | Can be switched back to the Python service | One tested command; password login never affected |

## Safety and security

| # | Requirement | Met when |
|---|---|---|
| S1 | Never sends a flash-writing, partitioning or reset command (B1) | Allowed commands are a fixed list in the code; a test checks that `3f`, `41`, `42`, `4f`, `10` and the reset and write-enable blobs are not in it |
| S2 | A sensor that reports no partitions is an error, never a reason to format | Unit test with a fake device |
| S3 | Images of unrecognised fingers are never written to disk (B2) | Folder unchanged after a failed verify |
| S4 | Templates of deleted fingerprints are removed soon after, without waiting for a touch (B2) | Removed within 1 minute of `fprintd-delete` while the service runs |
| S5 | Logs never contain images, keys, serial numbers or decrypted data, at any log level (B3) | Secret types have no debug output; log output is searched in a test |
| S6 | If the laptop's serial cannot be read, stop with a clear error (B5) | Unit test |
| S7 | Bad sensor data gives an error, not a crash or a wrong image (B14) | Tests with cut and altered packets |
| S8 | Uses maintained crypto libraries; MAC comparison is constant-time | Code review |
| S10 | The GUI runs as the normal user, never sees images or templates, and cannot approve a login | It only talks to fprintd over D-Bus; the root socket stays root-only |
| S9 | The service is sandboxed by systemd | Reviewed with `systemd-analyze security` |

## Performance

Current figures are from phase 1. Targets are goals until measured.

| # | Requirement | Python now | Target |
|---|---|---|---|
| P1 | Memory of the idle service | about 170 MB | under 60 MB |
| P2 | Idle CPU | starts `busctl` about 3 times a second | no polling while idle |
| P3 | Sensor ready after being idle | about 3.7 s (calculated from logs) | under 0.5 s |
| P4 | From frame 1 to the decision, when frame 1 already matches | about 0.22 s waiting for frames 2-4, plus matching | matching time only |
| P5 | Delay before noticing that a finger is needed | up to 0.3 s | under 0.05 s |
| P6 | First touch after the service starts | about 0.2 s to prepare 8 enrolled images | prepared in advance |

Measured on 133 logged captures: in the 91 where some frame matched the enrolled index finger, frame 1
already matched in 80. In 18 of them an earlier frame matched but frame 4 did not. The logs do not say which finger was used, so these are not proven to be correct matches.

## Quality

- No compiler or clippy warnings.
- `unsafe` only in the small OpenCV binding.
- Protocol tests run without the sensor and contain no real fingerprints or keys.

## Out of scope

- Other laptops with this sensor, and other sensor models.
- Building the calibration ourselves.
- Pairing, factory reset and any flash write.
- A better matcher, or proof of a low false-accept rate. The rewrite keeps today's matcher.
- Changes to PAM or login settings.
- Getting the driver into libfprint.
