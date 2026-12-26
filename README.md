# Fingerprint login on Linux for the ideapad520-fingerprint-linux-06cb-0081

Fingerprint login, `sudo`, lock screen and unlock-after-suspend on Linux for the
**Synaptics 06cb:0081** sensor (model *57K0 FM-3297-014*), found in laptops such as the
**Lenovo IdeaPad 520-15IKB (81BF)**. libfprint / fprintd have no driver for it
(`fprintd-enroll` says *NoSuchDevice*); this project adds one, built by reverse-engineering
Lenovo's Windows driver.

> **Status:** works on one Lenovo IdeaPad 520-15IKB with Debian 13 (trixie), GNOME/GDM,
> fprintd 1.94.5, libfprint 1.94.9. Not tested on other laptops yet; reports are welcome.
> Your password always keeps working as a fallback.

> **Experimental.** The matcher was tested with very few people. How often it accepts a wrong finger is not known.
> Do not use it on a laptop with important data, and do not use it for `sudo` if that worries you.
> - Your password still works and must stay strong. Anyone who knows it does not need your finger.
> - Touch the sensor only when *you* started something that asks for it.
> - Pairing erases the fingerprint setup of Windows.
> - To turn it off: `sudo pam-auth-update`, and in GNOME Settings > System > Users.

Check that you have this sensor:

```bash
lsusb -d 06cb:0081
```

## Install

### Recommended, for Debian 13: the ready packages (version 1.6.0)

For 64-bit Intel and AMD computers. No Rust and no building needed:

```bash
# add the package source once
sudo wget -O /usr/share/keyrings/fp0081.gpg https://hegazymohammed.github.io/ideapad520-fingerprint-linux-06cb-0081/fp0081.gpg
sudo wget -O /etc/apt/sources.list.d/fp0081.sources https://hegazymohammed.github.io/ideapad520-fingerprint-linux-06cb-0081/fp0081.sources
sudo apt update

sudo apt install fp0081d fp0081-ui      # or search for "fp0081" in Synaptic
sudo fp0081-setup
```

The packages are signed with the key `92E88D5374E3411290F27F0A81804954E1EDACE0`. Without the source, you can
download the two files from [packages/](packages) and install them with `sudo apt install ./file.deb`.

`fp0081-setup` checks the sensor. If it must be paired, it asks first, because pairing erases the
fingerprint setup of Windows. Then add a finger with the **Fingerprints** app. For login and `sudo` you
also need `sudo apt install libpam-fprintd`.

New versions arrive with the normal system updates. The packages are new:
they work on the author's laptop, where the sensor was already paired. Pairing from the package is untested.

### Build it yourself

`install.sh` sets up the original Python service. It is kept as a reference and for pairing; for daily use
take the Rust service, which can do much less if something in it goes wrong.

```bash
git clone https://github.com/Hegazymohammed/ideapad520-fingerprint-linux-06cb-0081.git && cd ideapad520-fingerprint-linux-06cb-0081
sudo sh install.sh        # libraries, driver in /opt/fp0081, pairs the sensor, starts the bridge
fprintd-enroll -f right-index-finger
fprintd-verify            # should say verify-match
sudo sh settings.sh       # turn on fingerprint login: 4 tries, lock screen, resume from suspend
```

After that works, you can switch to the rewrite in
Rust and add a window for your fingers. Rust itself comes from <https://rustup.rs>; Debian's
own version (1.85) is too old, because the app needs 1.92 or newer:

```bash
sudo apt install g++ pkg-config libopencv-features2d-dev libopencv-calib3d-dev libusb-1.0-0-dev libgtk-4-dev libadwaita-1-dev

(cd fp0081d && cargo build --release)      # build as your normal user
sudo bash fp0081d/switch-to-rust.sh        # goes back to Python by itself if it does not work

(cd fp0081-ui && cargo build --release)
bash fp0081-ui/install.sh                  # without sudo; then open "Fingerprints" from the app menu
```

Back to Python at any time: `sudo bash fp0081d/switch-to-python.sh` (add your fingers again after that). Details, updating and
troubleshooting: [docs/06-release.md](docs/06-release.md).

| | Python | Rust |
|---|---|---|
| Memory | about 170 MB | about 35 MB |
| Sensor ready after a rest | about 3.7 s (calculated from logs) | about 0.6 s |
| Decision after the first picture | at least 0.22 s | 0.05 to 0.3 s |
| Can write to the sensor's flash | yes, for pairing | no, those commands are not in the program |
| systemd limits | nearly the same as Rust | no capabilities, no internet, read-only system |

**Fingerprints app** (GTK 4): add, test and delete fingers, and see a message when a program asks for
your finger.

![Adding a finger in the Fingerprints app](docs/images/window.png)

![Messages: touch the sensor, recognised, not recognised](docs/images/messages.png)

Before running `settings.sh`, keep a root shell open (`sudo -i`) until you have checked that
`sudo -k && sudo true` works. To undo only the login settings: `sudo sh settings.sh undo`.
To remove everything: `sudo sh uninstall.sh`.

`install.sh` **factory-resets the sensor** and pairs it with a key derived from this laptop's
DMI serial. That erases any Windows pairing on the sensor; if you dual-boot, Windows will need to
re-pair (Windows Hello re-enroll).

## How it works

```
GNOME / sudo ──PAM── pam_fprintd ──D-Bus── fprintd + libfprint "virtual_device" driver
                                                    ▲  "SCAN <id>" over a root-only socket
                                                    │
                                    fp0081-bridge (this project, runs as root)
                                      │  1. waits until fprintd says finger-needed
                                      │  2. captures an image from the sensor (encrypted USB)
                                      │  3. matches it on the PC against enrolled templates
                                      ▼
                              Synaptics 06cb:0081 (USB)
```

1. **Talking to the sensor.** The 0081 belongs to the Validity/Synaptics family that
   [python-validity](https://github.com/uunicorn/python-validity) supports (90/97/9a/9d), with
   a TLS-like encrypted channel to the host. This repository carries a small fork of
   python-validity (`python-validity-0081/`, changes in `docs/python-validity-0081.patch`)
   that adds the 0081: its own signed blobs (init, reset, flash write-enable), its flash layout
   (template partition 0xb0000, no partition signature), no firmware extension, and a USB quirk
   (calling `set_configuration()` on an already configured 0081 makes it drop the next reply).
2. **Pairing.** `pair_0081.py` formats the sensor's flash and creates the TLS pairing with
   python-validity's own host key, like the Lenovo driver does on Windows.
3. **Capturing.** The 0081 is an *image* sensor: `lib0081.py` loads the capture program
   (`blobs_81/enroll_blob_6677.bin`), starts a capture (`blobs_81/capture_cmd_13729.bin`),
   polls until a finger is present and reads 112 x 112 pixel frames (~315 dpi, ~9 x 9 mm).
4. **Matching on the PC.** Unlike newer Synaptics sensors, the 0081 **does not match on the
   chip**: the Windows driver computes and stores templates itself. libfprint's usual matcher
   (NBIS/bozorth3 minutiae) fails on images this small (5-11 minutiae, even a self-match scores 0),
   so `matcher0081.py` uses SIFT keypoints on cleaned images plus a RANSAC rotation/translation
   check against each enrolled image; it needs >= 25 consistent points in two comparisons. On the author's data:
   genuine finger mostly 50-160, other fingers 0-5.
5. **fprintd integration.** fprintd runs libfprint's built-in `virtual_device` driver
   (`FP_VIRTUAL_DEVICE=/run/fprintd-0081/sock`). The bridge sends `SCAN <id>` *only while fprintd
   reports `finger-needed`* and drops a touch that comes too late. A verify passes only if `<id>` is the
   id fprintd stored at enrollment, and the bridge only sends that id when the image matches that
   template. Because stock fprintd and pam_fprintd are used, GNOME's lock screen, GDM login and
   `sudo` work unchanged. (fprintd shows the device as "Virtual device for debugging"; that is
   the libfprint driver's name.)

### How the protocol was found

Lenovo's driver (`huy103af07m6.exe`, Synaptics WBF driver 5.5.2731.1050) was run on Linux under
the patched Wine and sandbox from
[uunicorn/synaWudfBioUsb-sandbox](https://github.com/uunicorn/synaWudfBioUsb-sandbox), which log
every USB transfer and the decrypted TLS traffic. Recording the driver's factory reset, pairing,
enrollment and identification gave the 0081 blobs and the capture sequence; a replay test
(`dev-tools/replay_pairing_test.py`) checks that the Linux pairing sends the same commands as the
Windows driver. The recordings themselves are not published (they contain keys and fingerprints).

## Files

| Path | What |
|---|---|
| `install.sh`, `settings.sh`, `uninstall.sh` | install / login settings / removal |
| `fp0081d/` | the service rewritten in Rust, with its tests and switch scripts |
| `fp0081-ui/` | the Fingerprints app (Rust, GTK 4) |
| `packages/` | ready Debian packages |
| `packaging/` | builds the packages; contains `fp0081-setup` |
| `docs/` | analysis, requirements, design, testing and release notes |
| `tools/fp0081_bridge.py` | the bridge service between the sensor and fprintd |
| `tools/lib0081.py` | sensor session and image capture |
| `tools/matcher0081.py`, `tools/enhance0081.py` | image clean-up and the matcher |
| `tools/pair_0081.py`, `tools/factory_reset_0081.py` | pairing and reset |
| `python-validity-0081/` | python-validity 0.15 with 0081 support (MIT, see its LICENSE) |
| `blobs_81/` | capture program and capture command recorded from the Lenovo driver |
| `dev-tools/` | capture, evaluation and replay tools used during development |

## Security notes

- The matcher is new and was tuned on one person's fingers (about 60 touches). It rejected every
  other finger tested, but it has not been evaluated like a commercial matcher. Treat fingerprint
  as a convenience; keep a good password.
- There is no check for fake fingers, for example made of glue.
- A message like "a program asks for your finger" cannot say *which* program asks. A bad program could start `sudo`
  and wait for your touch. This is a known, disputed fprintd issue (CVE-2024-37408).
- The pairing secret is made from the laptop's serial number, which is often printed under the laptop. That is
  Synaptics' design. Knowing it does not log anyone in, because the finger is compared on the laptop.
- The sensor does not number its answers, so old ones can be played back within one connection by someone with
  access to its cable inside the laptop. The connection closes after 5 seconds without use.
- The sensor's own programs in `blobs_81/` and `blobs/` are encrypted by Synaptics. Nobody outside can read them.
- The Rust service has strict systemd limits, but still the user id of root: only root can read the serial number,
  the USB sensor and fprintd's folder.
- The socket `/run/fprintd-0081/sock` is root-only (0700). Anyone who can write to it can claim a
  scan, so do not loosen its permissions.
- The Rust service stores no pictures, only the points that it compares, root-only in
  `/var/lib/fp0081/templates/`. They are still private data: use disk encryption if the laptop may get
  stolen. The Python service stores pictures there.
- After a reboot, logging in with a finger cannot unlock the GNOME keyring (it is encrypted with
  your password); GNOME will ask for the password once.

Found a security problem? See [SECURITY.md](SECURITY.md).

## Known limitations

- `blobs_81/capture_cmd_13729.bin` was recorded on one sensor. If capture fails on yours, the
  capture command may contain per-sensor calibration; please open an issue with
  `journalctl -u fp0081-bridge`.
- Two enrolled fingers for one user have been tested with the Rust service, one with Python.
- The Rust service is new. On the author's laptop `sudo`, the lock screen, unlocking after suspend, login
  after a restart, and adding and deleting a finger work; see [docs/05-testing.md](docs/05-testing.md).
- Touches are captured while fprintd waits for a finger; between requests the sensor is idle.

## Author

[Hegazymohammed](https://github.com/Hegazymohammed)

## Credits and license

- [python-validity](https://github.com/uunicorn/python-validity) by uunicorn (MIT) - protocol,
  TLS and flash code this builds on.
- [synaWudfBioUsb-sandbox](https://github.com/uunicorn/synaWudfBioUsb-sandbox) and its patched
  Wine - used to run and record the Windows driver.
- libfprint / fprintd - the virtual_device driver and PAM module.
- The files in `blobs_81/` and `validitysensor/blobs_81.py` are Synaptics firmware commands
  recorded from Lenovo's driver, included for interoperability as python-validity does for other
  models.
