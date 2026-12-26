#!/usr/bin/env bash
set -euo pipefail
umask 022
cd "$(dirname -- "$0")/.."
. ./env.sh

package=sproutless
# Keep the Cargo target and desktop ID stable for existing launchers and pins.
legacy=broto-bravo
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["package"]["version"])')
dpkg --validate-version "$version"
architecture=$(dpkg --print-architecture)
if [[ "$architecture" != amd64 ]]; then
    echo 'Este empacotamento requer um ambiente Debian/Ubuntu amd64.' >&2
    exit 1
fi
maintainer=${DEB_MAINTAINER:-'Sproutless <sproutless@localhost>'}
destination=${1:-"$(realpath ..)/PC"}
mkdir -p -- "$destination"
destination=$(realpath "$destination")
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/build"
filename="${package}_${version}_${architecture}.deb"
scratch=$(mktemp -d "$destination/.$package-deb.XXXXXX")
trap 'rm -r -- "$scratch"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

stage="$scratch/debian/$package"
doc="$stage/usr/share/doc/$package"
install -d -m 0755 "$stage/DEBIAN" "$stage/usr/bin" "$doc" \
    "$stage/usr/share/applications" "$stage/usr/share/icons/hicolor/256x256/apps"
install -D -m 0644 assets/sproutless.svg "$stage/usr/share/icons/hicolor/scalable/apps/$legacy.svg"
install -m 0644 "tools/$legacy.desktop" "$stage/usr/share/applications/$legacy.desktop"
install -m 0644 "assets/$legacy.png" "$stage/usr/share/icons/hicolor/256x256/apps/$legacy.png"
python3 tools/licencas.py > "$doc/copyright"
install -m 0644 "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" "$doc/rust-COPYRIGHT-library.html"
if [[ -f ../README.md ]]; then
    install -m 0644 ../README.md "$doc/README.md"
fi

# Optional link-time baseline on newer hosts. The target still loads its
# own libm.so.6, and neither the library nor its path is installed.
if [[ -n "${BROTO_LIBM_DIR:-}" ]]; then
    libm_dir=$(realpath -e -- "$BROTO_LIBM_DIR")
    [[ -f "$libm_dir/libm.so" ]] || { echo "libm.so ausente em $libm_dir" >&2; exit 1; }
    cargo rustc --offline --locked -j1 --release --bin "$legacy" -- -L "native=$libm_dir"
else
    cargo build --offline --locked -j1 --release
fi
install -m 0755 "$CARGO_TARGET_DIR/release/$legacy" "$stage/usr/bin/$package"
ln -s "$package" "$stage/usr/bin/$legacy"

# Calcula versões mínimas das bibliotecas de acordo com o executável gerado.
# O OpenGL é carregado em tempo de execução pelo SDL e precisa ser explícito.
cat > "$scratch/debian/control" <<EOF
Source: $package
Section: games
Priority: optional
Maintainer: $maintainer

Package: $package
Architecture: $architecture
Description: Sproutless
EOF
shlibs=$(cd "$scratch" && dpkg-shlibdeps -O -e"debian/$package/usr/bin/$package")
if [[ "$shlibs" != shlibs:Depends=* || "$shlibs" == shlibs:Depends= ]]; then
    echo 'Não foi possível determinar as dependências do executável.' >&2
    exit 1
fi
dependencies=${shlibs#shlibs:Depends=}
installed_size=$(du -sk "$stage/usr" | cut -f1)
cat > "$stage/DEBIAN/control" <<EOF
Package: $package
Version: $version
Section: games
Priority: optional
Architecture: $architecture
Maintainer: $maintainer
Installed-Size: $installed_size
Provides: $legacy (= $version)
Conflicts: $legacy
Replaces: $legacy
Depends: $dependencies, libgl1
Recommends: curl
Description: Sproutless - ação botânica em primeira pessoa
 Jogo de ação em português, inglês e espanhol, com modos solo e em rede local.
 Requer suporte gráfico a OpenGL 3.3 ou superior.
EOF

dpkg-deb --threads-max=2 --root-owner-group --build "$stage" "$scratch/$filename"
dpkg-deb --info "$scratch/$filename"
mv -fT -- "$scratch/$filename" "$destination/$filename"
printf 'Pacote criado: %s\n' "$destination/$filename"
