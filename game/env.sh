# Fonte opcional para a compilação isolada, sem alterar o perfil do usuário.
export BROTO_CACHE="${BROTO_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/broto-bravo}"
if [ -x "$BROTO_CACHE/cargo/bin/cargo" ]; then
  export RUSTUP_HOME="$BROTO_CACHE/rustup" CARGO_HOME="$BROTO_CACHE/cargo"
  export PATH="$CARGO_HOME/bin:$PATH"
fi
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$BROTO_CACHE/target}"
export CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=1
