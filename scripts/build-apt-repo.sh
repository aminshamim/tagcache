#!/usr/bin/env bash
# Build a signed APT repository from a folder of .deb files.
#
#   build-apt-repo.sh DEB_DIR OUT_DIR
#
# OUT_DIR becomes the repository root (published at https://aminshamim.github.io/tagcache/apt):
#   tagcache.gpg                      the public key users install
#   pool/main/t/tagcache/*.deb        the packages
#   dists/stable/...                  the signed index
#
# Signs with the default secret key of the current GnuPG home (set APT_SIGNING_KEY_ID to pick one).
# Needs dpkg-scanpackages (dpkg-dev), apt-ftparchive (apt-utils) and gpg.
set -euo pipefail

debs=${1:?usage: build-apt-repo.sh DEB_DIR OUT_DIR}
out=${2:?usage: build-apt-repo.sh DEB_DIR OUT_DIR}
key=${APT_SIGNING_KEY_ID:-}
sign=(gpg --batch --yes ${key:+--local-user "$key"})

pool="$out/pool/main/t/tagcache"
mkdir -p "$pool"
# Only the versioned files (tagcache_1.1.0_amd64.deb); the tagcache-linux-*.deb files are copies of them.
# A file that is not a readable package (some old releases have one) is left out instead of
# stopping the whole repository from being published.
count=0
for deb in "$debs"/tagcache_*.deb; do
  if dpkg-deb --field "$deb" Package >/dev/null 2>&1; then
    cp "$deb" "$pool/"
    count=$((count + 1))
  else
    echo "::warning::Skipping $(basename "$deb"): not a valid .deb file"
  fi
done
if [ "$count" -eq 0 ]; then
  echo "No valid .deb files in $debs" >&2
  exit 1
fi

cd "$out"
for arch in amd64 arm64; do
  dir="dists/stable/main/binary-$arch"
  mkdir -p "$dir"
  dpkg-scanpackages --arch "$arch" --multiversion pool > "$dir/Packages"
  gzip -9 --keep --force --no-name "$dir/Packages"
  echo "$arch: $(grep -c '^Package:' "$dir/Packages" || true) package(s)"
done

apt-ftparchive \
  -o APT::FTPArchive::Release::Origin=TagCache \
  -o APT::FTPArchive::Release::Label=TagCache \
  -o APT::FTPArchive::Release::Suite=stable \
  -o APT::FTPArchive::Release::Codename=stable \
  -o APT::FTPArchive::Release::Architectures="amd64 arm64" \
  -o APT::FTPArchive::Release::Components=main \
  -o APT::FTPArchive::Release::Description="TagCache packages" \
  release dists/stable > Release.new
mv Release.new dists/stable/Release

"${sign[@]}" --armor --detach-sign --output dists/stable/Release.gpg dists/stable/Release
"${sign[@]}" --clearsign --output dists/stable/InRelease dists/stable/Release
gpg --batch --yes --export ${key:+"$key"} > tagcache.gpg

echo "APT repository written to $out"
