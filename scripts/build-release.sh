#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

TARGET_MODE="${1:-linux}"
DIST_DIR="$ROOT_DIR/dist"

build_linux() {
  echo "==> Building Linux release binary (idea-space)..."
  cargo build --release -p pm_ui --locked

  mkdir -p "$DIST_DIR/linux"
  cp "$ROOT_DIR/target/release/idea-space" "$DIST_DIR/linux/idea-space-linux-x86_64"

  if command -v cargo-packager >/dev/null 2>&1; then
    echo "==> Packaging Linux formats via cargo-packager..."
    (cd crates/pm_ui && cargo packager --release --formats deb) || echo "warn: deb packaging skipped"
    (cd crates/pm_ui && cargo packager --release --formats pacman) || echo "warn: pacman packaging skipped"
    (cd crates/pm_ui && cargo packager --release --formats appimage) || echo "warn: appimage packaging skipped"
    find "$ROOT_DIR/target/packager" -maxdepth 2 -type f \
      \( -name "*.deb" -o -name "*.AppImage" -o -name "*.tar.gz" -o -name "PKGBUILD" \) \
      -exec cp {} "$DIST_DIR/linux/" \; 2>/dev/null || true
  else
    echo "note: cargo-packager not found (install with: cargo install cargo-packager --locked)"
  fi

  if command -v cargo-generate-rpm >/dev/null 2>&1; then
    echo "==> Packaging RPM..."
    cargo generate-rpm -p crates/pm_ui || echo "warn: rpm packaging skipped"
    find "$ROOT_DIR/target/generate-rpm" -maxdepth 2 -type f -name "*.rpm" \
      -exec cp {} "$DIST_DIR/linux/" \; 2>/dev/null || true
  fi

  (cd "$DIST_DIR/linux" && sha256sum * > SHA256SUMS.txt)
  echo "==> Linux release artifacts ready in: $DIST_DIR/linux"
  ls -lh "$DIST_DIR/linux"
}

build_windows() {
  if ! command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1; then
    echo "error: x86_64-w64-mingw32-gcc not found."
    echo "Install on Arch/CachyOS:"
    echo "  sudo pacman -S mingw-w64-gcc"
    echo "  rustup target add x86_64-pc-windows-gnu"
    return 1
  fi

  if ! rustup target list --installed | grep -qx "x86_64-pc-windows-gnu"; then
    echo "==> Adding Rust target x86_64-pc-windows-gnu..."
    rustup target add x86_64-pc-windows-gnu
  fi

  echo "==> Cross-compiling Windows release binary (idea-space.exe)..."
  cargo build --release --target x86_64-pc-windows-gnu -p pm_ui --locked

  mkdir -p "$DIST_DIR/windows"
  cp "$ROOT_DIR/target/x86_64-pc-windows-gnu/release/idea-space.exe" "$DIST_DIR/windows/idea-space.exe"
  if command -v zip >/dev/null 2>&1; then
    (cd "$DIST_DIR/windows" && zip -q -9 Idea-windows-x86_64-portable.zip idea-space.exe)
  elif command -v python3 >/dev/null 2>&1; then
    python3 -c 'import zipfile, pathlib; d = pathlib.Path("dist/windows"); z = zipfile.ZipFile(d / "Idea-windows-x86_64-portable.zip", "w", zipfile.ZIP_DEFLATED); z.write(d / "idea-space.exe", "idea-space.exe"); z.close()'
  fi
  (cd "$DIST_DIR/windows" && sha256sum * > SHA256SUMS.txt)
  echo "==> Windows release artifacts ready in: $DIST_DIR/windows"
  ls -lh "$DIST_DIR/windows"
}

case "$TARGET_MODE" in
  linux)
    build_linux
    ;;
  windows)
    build_windows
    ;;
  all)
    build_linux
    if command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1; then
      build_windows
    else
      echo "note: skipping Windows cross-build (mingw-w64-gcc not installed)"
    fi
    ;;
  *)
    echo "Usage: $0 [linux|windows|all]"
    exit 1
    ;;
esac
