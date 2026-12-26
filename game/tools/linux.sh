#!/usr/bin/env bash
# Derive both formats from the same verified Debian payload. No post-install scripts.
set -euo pipefail
umask 022
cd "$(dirname "$0")/.."
out=${1:-../PC}
out=$(realpath -e "$out")
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml","rb"))["package"]["version"])')
deb="$out/sproutless_${version}_amd64.deb"
[[ $(dpkg-deb -f "$deb" Package) = sproutless &&
   $(dpkg-deb -f "$deb" Version) = "$version" &&
   $(dpkg-deb -f "$deb" Architecture) = amd64 ]]
# v0.8.5 falls back to temporary extraction when FUSE is unavailable.
# https://github.com/VHSgunzo/uruntime/releases/download/v0.8.5/uruntime-appimage-squashfs-lite-x86_64
runtime=$(realpath -e "${RUNTIME_X86_64:?Indique o uruntime-appimage-squashfs-lite-x86_64 v0.8.5}")
echo "95fcae18298788ee08e8fc29c4e33ac85dcd2b01fb631dda33d60b8ab8e5b4a5  $runtime" | sha256sum -c -
sdl=$(realpath -e "${SDL2_ROOT:?Indique a raiz do pacote SDL2 para Linux amd64}")
scratch=$(mktemp -d "$out/.linux.XXXXXXXX")
trap 'rm -rf -- "$scratch"' EXIT
app="$scratch/AppDir"
dpkg-deb --threads-max=2 -x "$deb" "$app"
# The RPM has native dependency metadata and uses the distribution's SDL.
export SPROUTLESS_PAYLOAD="$app"
mkdir -p "$scratch/db"
rpmbuild -bb --define "_topdir $scratch/rpm" --define "game_version $version" \
    --define "_dbpath $scratch/db" \
    --define '_buildhost localhost' --define '_binary_payload w6.zstdio' \
    --define '_smp_build_ncpus 2' tools/sproutless.spec
rpm="sproutless-$version-1.x86_64.rpm"
test -s "$scratch/rpm/RPMS/x86_64/$rpm"

# Bundle the SDL runtime, never the host's graphics drivers or libc.
install -Dm755 "$sdl/usr/lib/x86_64-linux-gnu/libSDL2-2.0.so.0" "$app/usr/lib/libSDL2-2.0.so.0"
install -m644 "$sdl/usr/share/doc/libsdl2-2.0-0/copyright" "$app/usr/share/doc/sproutless/SDL2-COPYRIGHT"
install -m644 tools/uruntime-LICENSE.txt "$app/usr/share/doc/sproutless/uruntime-LICENSE.txt"
sed 's|^Exec=.*|Exec=sproutless|;s|^Icon=.*|Icon=sproutless|' \
    "$app/usr/share/applications/broto-bravo.desktop" > "$app/sproutless.desktop"
cp assets/broto-bravo.png "$app/sproutless.png"
ln -s sproutless.png "$app/.DirIcon"
cat > "$app/AppRun" <<'LAUNCH'
#!/bin/sh
set -eu
app=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
export LD_LIBRARY_PATH="$app/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
exec "$app/usr/bin/sproutless" "$@"
LAUNCH
chmod 755 "$app/AppRun"
image="Sproutless-$version-x86_64.AppImage"
mksquashfs "$app" "$scratch/payload" -noappend -all-root -no-xattrs -no-progress \
    -processors 2 -comp zstd -Xcompression-level 6 -b 1M
cat "$runtime" "$scratch/payload" > "$scratch/$image"
chmod 755 "$scratch/$image"
# Keep the default 350 MiB limit for automatic extraction.
[[ $(stat -c %s "$scratch/$image") -le 367001600 ]]
[[ $("$scratch/$image" --appimage-offset) == "$(stat -c %s "$runtime")" ]]
mv -fT "$scratch/rpm/RPMS/x86_64/$rpm" "$out/$rpm"
mv -fT "$scratch/$image" "$out/$image"
echo "$out/$rpm"
echo "$out/$image"
