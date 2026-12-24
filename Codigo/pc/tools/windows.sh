#!/usr/bin/env bash
# Cria um instalador por usuário. Exige SDL2 de desenvolvimento para MinGW x64.
set -euo pipefail
umask 022
cd "$(dirname "$0")/.."
. ./env.sh
target=x86_64-pc-windows-gnu
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["package"]["version"])')
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
sdl=$(realpath -e "${SDL2_MINGW:?Indique o diretório x86_64-w64-mingw32 de SDL2-devel para MinGW}")
mingw_license=${MINGW_LICENSE:-/usr/share/doc/mingw-w64-common/copyright}
dest=${1:-../../PC}
mkdir -p "$dest"
dest=$(realpath "$dest")
name="Sproutless-$version-Setup-x64.exe"
temp=$(mktemp -d "$dest/.windows.XXXXXXXX")
trap 'rm -rf -- "$temp"' EXIT
for dep in "$sdl/bin/SDL2.dll" "$sdl/lib/libSDL2.dll.a" "$sdl/../LICENSE.txt" "$mingw_license"; do
    [[ -s $dep ]] || { echo "Arquivo necessário ausente: $dep" >&2; exit 1; }
done
cp "$sdl/bin/SDL2.dll" "$temp/SDL2.dll"
cp "$sdl/../LICENSE.txt" "$temp/SDL2-LICENSE.txt"
cp "$mingw_license" "$temp/MinGW-LICENSE.txt"
python3 tools/licencas.py --windows > "$temp/Notices.txt"
cp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" "$temp/rust-COPYRIGHT-library.html"

# Include the native resolution and small icons for shortcuts and the taskbar.
for size in 16 32 48 64; do
    ffmpeg -nostdin -hide_banner -loglevel error -threads 1 -filter_threads 1 \
        -i assets/broto-bravo.png -vf "scale=$size:$size:flags=lanczos" -threads 1 "$temp/$size.png"
done
icotool -c -o "$temp/game.ico" "$temp"/{16,32,48,64}.png -r assets/broto-bravo.png
printf '#define VERSION_STR "%s"\n#define VERSION_LIST %s,0\n' "$version" "${version//./,}" > "$temp/version.h"
cp tools/windows/game.{rc,manifest} "$temp"
(cd "$temp" && x86_64-w64-mingw32-windres -i game.rc -O coff -o game.o)

export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/build"
cargo rustc --locked --offline -j1 --release --target "$target" --bin broto-bravo -- \
    -L "native=$sdl/lib" -C "link-arg=$temp/game.o" -C link-arg=-Wl,--no-insert-timestamp
cp "$CARGO_TARGET_DIR/$target/release/broto-bravo.exe" "$temp/Sproutless.exe"
makensis -V2 "-DVERSION=$version" "-DDATA=$temp" "-DOUTPUT=$temp/$name" tools/windows/setup.nsi
mv -fT -- "$temp/$name" "$dest/$name"
echo "Instalador em $dest/$name"
