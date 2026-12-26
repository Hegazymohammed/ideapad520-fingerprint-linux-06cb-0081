#!/bin/bash
# Publishes the packages in packages/ as a signed package source (APT repository) on the
# gh-pages branch, which GitHub Pages serves. Run it as your normal user, without sudo:
#   bash packaging/publish-apt.sh
# It needs your signing key; see docs/06-release.md. The key never leaves your computer.
set -e
[ "$(id -u)" != 0 ] || { echo "Run it as your normal user, without sudo."; exit 1; }
cd "$(dirname "$0")/.."
repo=$PWD
suite=trixie    # the packages need the library versions of Debian 13
key_name="fp0081 packages"

for tool in apt-ftparchive gpg git; do
    command -v $tool > /dev/null || { echo "$tool is missing. Install: sudo apt install apt-utils gnupg git"; exit 1; }
done
mapfile -t keys < <(gpg --batch --with-colons --list-secret-keys "$key_name" 2>/dev/null |
    awk -F: '$1 == "sec" { want = 1 } $1 == "fpr" && want { print $10; want = 0 }')
[ ${#keys[@]} = 1 ] || { echo "Found ${#keys[@]} signing keys named \"$key_name\", but exactly one is needed. See docs/06-release.md."; exit 1; }
key=${keys[0]}

origin=$(git remote get-url origin)
path=${origin%.git}
name=${path##*/}
owner=${path%/*}
owner=${owner##*[/:]}
url=${FP0081_URL:-https://${owner,,}.github.io/$name}

(cd packages && sha256sum --quiet -c SHA256SUMS) || { echo "packages/ does not match SHA256SUMS."; exit 1; }

work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
site=$work/site
git init -q -b gh-pages "$site"
git -C "$site" remote add origin "$origin"
# Empty output: the branch does not exist yet. An error (no network) stops the script.
if [ -n "$(git ls-remote "$origin" refs/heads/gh-pages)" ]; then
    git -C "$site" fetch -q --depth 1 origin gh-pages
    git -C "$site" reset -q --hard FETCH_HEAD
fi

cd "$site"
if [ -e fp0081.gpg ] && ! gpg --batch --with-colons --show-keys fp0081.gpg | grep -q "^fpr:.*:$key:"; then
    echo "The published packages were signed with another key. Everybody who added the source would get"
    echo "an error. Use the old key, or delete fp0081.gpg in the gh-pages branch if you want a new one."
    exit 1
fi
mkdir -p pool
for deb in "$repo"/packages/*.deb; do
    file=pool/$(basename "$deb")
    if [ -e "$file" ] && ! cmp -s "$deb" "$file"; then
        echo "$(basename "$deb") is published already with other contents. Raise the version first."
        exit 1
    fi
    cp "$deb" "$file"
done

[ ! -e dists ] || rm -r dists
lists=dists/$suite/main/binary-amd64
mkdir -p "$lists/by-hash/SHA256"
apt-ftparchive --arch amd64 packages pool > "$lists/Packages"
gzip -9nk "$lists/Packages"
apt-ftparchive -o APT::FTPArchive::Release::Origin=fp0081 -o APT::FTPArchive::Release::Label=fp0081 \
    -o APT::FTPArchive::Release::Suite=$suite -o APT::FTPArchive::Release::Codename=$suite \
    -o APT::FTPArchive::Release::Architectures=amd64 -o APT::FTPArchive::Release::Components=main \
    -o APT::FTPArchive::Release::MD5=false -o APT::FTPArchive::Release::SHA1=false \
    -o APT::FTPArchive::Release::SHA512=false \
    -o APT::FTPArchive::Release::Acquire-By-Hash=yes release dists/$suite > "$work/Release"
mv "$work/Release" dists/$suite/Release
for list in "$lists"/Packages*; do
    cp "$list" "$lists/by-hash/SHA256/$(sha256sum "$list" | cut -d' ' -f1)"
done

echo "Signing. Your computer may ask for the password of your key."
gpg --yes --local-user "$key" --clearsign -o dists/$suite/InRelease dists/$suite/Release
gpg --yes --local-user "$key" --armor --detach-sign -o dists/$suite/Release.gpg dists/$suite/Release
gpg --export "$key" > fp0081.gpg

cat > fp0081.sources <<SOURCES
Types: deb
URIs: $url
Suites: $suite
Components: main
Architectures: amd64
Signed-By: /usr/share/keyrings/fp0081.gpg
SOURCES
touch .nojekyll
cat > index.html <<HTML
<!DOCTYPE html>
<html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<title>fp0081 packages</title>
<style>:root { color-scheme: light dark } body { max-width: 46rem; margin: 3rem auto; padding: 0 1rem; font: 1rem/1.5 sans-serif } pre { overflow-x: auto; padding: 1rem; border: 1px solid #8886 }</style>
<h1>Packages for the fingerprint sensor 06cb:0081</h1>
<p>For Debian 13 on 64-bit Intel and AMD computers. Add this source once:</p>
<pre>sudo wget -O /usr/share/keyrings/fp0081.gpg $url/fp0081.gpg
sudo wget -O /etc/apt/sources.list.d/fp0081.sources $url/fp0081.sources
sudo apt update</pre>
<p>Then install <code>fp0081d</code> and <code>fp0081-ui</code> with Synaptic or apt, and run <code>sudo fp0081-setup</code>.</p>
<p>Key fingerprint: <code>$key</code></p>
<p><a href="https://github.com/$owner/$name">Source code and documentation</a></p>
</html>
HTML

git add -A
if git diff --cached --quiet; then
    echo "Nothing to publish."
    exit 0
fi
git -c user.name="$(git -C "$repo" config user.name)" -c user.email="$(git -C "$repo" config user.email)" \
    -c commit.gpgsign=false commit -q -m "Publish packages"
git push -q origin gh-pages
echo "OK: published. Address: $url"
