#!/bin/bash
# Builds the Debian packages fp0081d and fp0081-ui into packaging/out. No sudo needed.
#   bash packaging/build-deb.sh
set -e
[ "$(id -u)" != 0 ] || { echo "Run it as your normal user, without sudo."; exit 1; }
cd "$(dirname "$0")/.."
repo=$PWD
arch=$(dpkg --print-architecture)
maintainer="Hegazymohammed <78029940+Hegazymohammed@users.noreply.github.com>"
homepage=https://github.com/Hegazymohammed/ideapad520-fingerprint-linux-06cb-0081
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
umask 022
mkdir -p packaging/out

# Without this the programs would contain the path of your home folder.
export RUSTFLAGS="--remap-path-prefix=$HOME=/build" CFLAGS="-O2 -ffile-prefix-map=$HOME=/build"
export CXXFLAGS=$CFLAGS CARGO_TARGET_DIR=$repo/packaging/target
for part in fp0081d fp0081-ui; do
    (cd $part && cargo build --release --locked)
done

# package <name> <section> <depends> <suggests> <description>; the files are in $work/<name>
package() {
    local name=$1 root=$work/$1 version libraries
    version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$name/Cargo.toml" | head -1)
    mkdir -p "$root/DEBIAN" "$root/usr/share/doc/$name" "$work/debian"
    # The long license text comes from the LICENSE file.
    sed -n '/^Permission/,/^SOFTWARE\./p' LICENSE | sed 's/^$/./; s/^/ /' > "$work/mit"
    sed -e "/@MIT@/{r $work/mit" -e 'd}' packaging/copyright > "$root/usr/share/doc/$name/copyright"
    printf '%s (%s) unstable; urgency=low\n\n  * See %s\n\n -- %s  %s\n' "$name" "$version" "$homepage" \
        "$maintainer" "$(git log -1 --format=%cD)" | gzip -9n > "$root/usr/share/doc/$name/changelog.gz"
    # Which library packages the program needs.
    printf 'Source: %s\n\nPackage: %s\nArchitecture: any\n' "$name" "$name" > "$work/debian/control"
    libraries=$(cd "$work" && dpkg-shlibdeps -O "$(find "$root" -type f -perm -100 -name "$name")" 2>/dev/null | sed 's/^shlibs:Depends=//')
    [ -n "$libraries" ] || { echo "dpkg-shlibdeps found no libraries"; exit 1; }
    cat > "$root/DEBIAN/control" <<CONTROL
Package: $name
Version: $version
Architecture: $arch
Maintainer: $maintainer
Installed-Size: $(du -sk --exclude=DEBIAN "$root" | cut -f1)
Depends: $libraries, $3
Suggests: $4
Section: $2
Priority: optional
Homepage: $homepage
Description: $5
CONTROL
    (cd "$root" && find . -type f ! -path './DEBIAN/*' -printf '%P\0' | sort -z | xargs -0 md5sum > DEBIAN/md5sums)
    dpkg-deb --root-owner-group --build "$root" packaging/out > /dev/null
    echo "packaging/out/${name}_${version}_$arch.deb"
}

root=$work/fp0081d
install -D -s -m 0755 "$CARGO_TARGET_DIR/release/fp0081d" "$root/usr/libexec/fp0081d"
install -D -m 0755 packaging/fp0081-setup "$root/usr/sbin/fp0081-setup"
mkdir -p "$root/usr/lib/systemd/system" "$root/DEBIAN"
sed 's|/usr/local/libexec|/usr/libexec|' fp0081d/fp0081d.service > "$root/usr/lib/systemd/system/fp0081d.service"
# Only the parts of the Python version that pair the sensor.
for file in tools/{pv_env,lib0081,factory_reset_0081,pair_0081}.py blobs_81/*.bin python-validity-0081/validitysensor/*.py; do
    install -D -m 0644 "$file" "$root/usr/share/fp0081d/$file"
done
for script in postinst prerm postrm; do
    install -m 0755 "packaging/fp0081d.$script" "$root/DEBIAN/$script"
done
package fp0081d admin "fprintd, python3, python3-usb, python3-cryptography" "fp0081-ui, libpam-fprintd" \
"fingerprint service for the Synaptics 06cb:0081 sensor
 Makes the fingerprint sensor 06cb:0081 work with fprintd, so that sudo, the
 lock screen and the login screen can use it. It is found in laptops such as
 the Lenovo IdeaPad 520-15IKB.
 .
 After installing, run \"sudo fp0081-setup\" once. It asks before it pairs the
 sensor, because pairing erases the fingerprint setup of Windows.
 .
 So far it is tested on one laptop only."

root=$work/fp0081-ui id=org.fp0081.Fingerprints
install -D -s -m 0755 "$CARGO_TARGET_DIR/release/fp0081-ui" "$root/usr/bin/fp0081-ui"
install -D -m 0644 fp0081-ui/data/$id.svg "$root/usr/share/icons/hicolor/scalable/apps/$id.svg"
mkdir -p "$root/usr/share/applications" "$root/etc/xdg/autostart" "$root/DEBIAN"
sed 's|@PROGRAM@|/usr/bin/fp0081-ui|' fp0081-ui/data/$id.desktop > "$root/usr/share/applications/$id.desktop"
sed 's|@PROGRAM@|/usr/bin/fp0081-ui --watch|; $aNoDisplay=true' fp0081-ui/data/$id.desktop > "$root/etc/xdg/autostart/$id.desktop"
echo /etc/xdg/autostart/$id.desktop > "$root/DEBIAN/conffiles"
package fp0081-ui gnome fprintd fp0081d \
"window to add, test and delete fingerprints
 Shows both hands: click a finger to add it for fingerprint login. Added
 fingers can be tested and deleted. A message appears when a program asks for
 a finger, and shows whether it was recognised.
 .
 It works through fprintd and never sees fingerprint pictures."
