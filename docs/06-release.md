# Phase 6: Build, install, troubleshoot

For Debian 13 with GNOME 48. Other systems are not tested.

## What gets installed

| Part | Where | Runs as |
|---|---|---|
| Rust service `fp0081d` | `/usr/local/libexec/fp0081d`, `/etc/systemd/system/fp0081d.service` | root, with few rights |
| Python service `fp0081-bridge` | `/opt/fp0081`, `/etc/systemd/system/fp0081-bridge.service` | root |
| Fingerprints app `fp0081-ui` | `~/.local/bin`, app menu entry, icon, autostart entry | your user |
| Enrolled fingers | `/var/lib/fp0081/templates` (root only). Rust saves points; Python saves pictures | |

Only one of the two services runs at a time. Install the Python version first: it pairs the sensor and
connects fprintd. The Rust version never writes to the sensor's flash, so it cannot do the pairing.

## Build

```bash
sudo apt install g++ pkg-config libopencv-features2d-dev libopencv-calib3d-dev libusb-1.0-0-dev
cd fp0081d && cargo build --release
```

Install Rust from <https://rustup.rs>. The code was built with Rust 1.100. The app needs
1.92 or newer, so Debian's own version (1.85) is too old. The app also needs `libgtk-4-dev` and `libadwaita-1-dev`:

```bash
cd fp0081-ui && cargo build --release
```

Build as your normal user, not with `sudo`.

## Install, update, switch back

```bash
sudo bash fp0081d/switch-to-rust.sh       # also installs a new version after "cargo build"
sudo bash fp0081d/switch-to-python.sh     # back to Python, now and after a restart
bash fp0081-ui/install.sh                 # the app, also for updates
```

`switch-to-rust.sh` waits until the sensor works. If it does not, it starts Python again. None of these
commands changes PAM (login) settings, and the password always works. Going to Rust keeps the
enrolled fingers. Going back to Python does not: the Rust service replaces the pictures that Python needs.

## Debian packages

`packages/` holds the ready packages. To build them again, for example after a change:

```bash
bash packaging/build-deb.sh               # writes to packaging/out, no sudo
```

The version comes from the two `Cargo.toml` files. Raise it for every release, or apt will not see an
update. Run `cargo build` afterwards, so that `Cargo.lock` has the same version.

| Package | Contents |
|---|---|
| `fp0081d` | the service, `fp0081-setup`, and the Python tools that are needed for pairing |
| `fp0081-ui` | the Fingerprints app |

- Installing never touches the sensor. `sudo fp0081-setup` does: it checks the pairing, asks before
  pairing (you must type `PAIR`), connects fprintd and starts the service. If the service does not work,
  it restores what ran before.
- It replaces a service installed with `switch-to-rust.sh`. Enrolled fingers stay.
- If the app was installed with `fp0081-ui/install.sh`, remove that copy first:
  `bash fp0081-ui/install.sh remove`. Otherwise the old copy is used.
- `sudo apt remove fp0081d fp0081-ui` keeps the enrolled pictures; `sudo apt purge fp0081d` deletes them,
  unless the Python service is still installed.

The packages cannot be part of Debian itself, because the recorded sensor commands have no free license.

## Package source (for Synaptic and updates)

`packaging/publish-apt.sh` puts the files of `packages/` into a signed package source on the `gh-pages`
branch. GitHub Pages serves it.

Once:

1. Create the signing key. It asks for a password; choose a strong one:

   ```bash
   gpg --quick-generate-key "fp0081 packages (Hegazymohammed) <78029940+Hegazymohammed@users.noreply.github.com>" ed25519 sign never
   ```

2. Keep a backup of it on a USB stick, never in this repository:
   `gpg --export-secret-keys --armor "fp0081 packages" > fp0081-secret-key.asc`
3. Run `bash packaging/publish-apt.sh`.
4. On GitHub: Settings > Pages > Deploy from a branch > `gh-pages`, folder `/ (root)`, Save.

For every new version: raise the version in both `Cargo.toml` files, run `bash packaging/build-deb.sh`,
replace the files in `packages/`, run `(cd packages && sha256sum *.deb > SHA256SUMS)`, commit, push, and
run `publish-apt.sh` again.

- Whoever has the key and its password can send updates to everybody who added the source.
- Without the old key, all users must add the source again.
- Renaming the repository changes the address, and GitHub Pages does not redirect the old one. Users
  would get no more updates.

## Remove

```bash
bash fp0081-ui/install.sh remove          # only the app
sudo sh uninstall.sh                      # both services, their files and the enrolled pictures
```

## udev rules

None are needed: the services run as root. A rule that gives normal users access to the sensor was used
during development only. Do not install one, because it lets every program of that user talk to the sensor.

## Troubleshooting

First look at the messages. They contain times and scores, never pictures or keys:

```bash
systemctl status fp0081d
sudo journalctl -u fp0081d -b
```

| Problem | What to do |
|---|---|
| "the pictures are too weak" | Cover the whole sensor and hold the finger for a second. Clean the sensor |
| Your finger is often refused | Look at the scores: 25 is needed. Delete the finger and add it again, touching with slightly different parts |
| "Another program is using the sensor" | Both services were started, or another request is open. `systemctl status fp0081d fp0081-bridge` |
| Nothing happens when a program should ask | Run `fprintd-verify`. If that works, the PAM setting is missing: see `settings.sh` |
| Adding a finger does not finish | Cancel and start again. Lift the finger for about a second between touches |
| No message at the top of the screen | Run `bash fp0081-ui/install.sh` again, and check Settings > Notifications |
| GNOME asks for the password after logging in with a finger | Normal: the keyring is encrypted with the password |
| It does not work on another laptop with this sensor | The capture command was recorded on one sensor and may hold its calibration. Please open an issue with the messages above |
