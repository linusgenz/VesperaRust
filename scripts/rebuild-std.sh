#!/usr/bin/env bash
# Rebuilds the prebuilt rust-std sysroot for x86_64-unknown-vespera (with embedded
# LLVM bitcode for LTO) from VesperaRust/rust/library and installs it into
# VesperaRust/install/lib/rustlib/x86_64-unknown-vespera/lib/.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
VESPERA_RUST_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
RUST_SRC="${VESPERA_RUST_DIR}/rust"
INSTALL_DIR="${VESPERA_RUST_DIR}/install"
TARGET="x86_64-unknown-vespera"
DEST_LIB="${INSTALL_DIR}/lib/rustlib/${TARGET}/lib"
BUILD_DIR="${VESPERA_RUST_DIR}/target-std-rebuild"

CARGO_BIN="${CARGO:-cargo}"
if ! command -v "${CARGO_BIN}" >/dev/null 2>&1 && [[ -x "${HOME}/.cargo/bin/cargo" ]]; then
    CARGO_BIN="${HOME}/.cargo/bin/cargo"
fi

echo "[rebuild-std] Building sysroot for ${TARGET}..."
rm -rf "${BUILD_DIR}"
RUSTC_BOOTSTRAP=1 \
RUSTFLAGS="-Zforce-unstable-if-unmarked --cfg=bootstrap -C embed-bitcode=yes" \
CARGO_TARGET_DIR="${BUILD_DIR}" \
    "${CARGO_BIN}" +vespera build \
    --manifest-path "${RUST_SRC}/library/sysroot/Cargo.toml" \
    --target "${TARGET}" \
    --release \
    --locked

echo "[rebuild-std] Installing .rlib/.rmeta into ${DEST_LIB}..."
mkdir -p "${DEST_LIB}"
rm -f "${DEST_LIB}"/lib*.rlib "${DEST_LIB}"/lib*.rmeta
find "${BUILD_DIR}/${TARGET}/release/build" \( -name "lib*.rlib" -o -name "lib*.rmeta" \) -print0 | \
    while IFS= read -r -d '' f; do
        cp -f "${f}" "${DEST_LIB}/"
    done

rm -rf "${BUILD_DIR}"
echo "[rebuild-std] Done."
