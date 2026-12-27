#!/bin/sh
# For a universal build, Tauri joins the Intel and Apple silicon versions of the main
# program only. This script does the same for stackkey-cli before Tauri makes the bundle.
set -eu

[ "${TAURI_ENV_TARGET_TRIPLE:-}" = universal-apple-darwin ] || exit 0

target=../target
lipo -create -output "$target/universal-apple-darwin/release/stackkey-cli" \
  "$target/aarch64-apple-darwin/release/stackkey-cli" \
  "$target/x86_64-apple-darwin/release/stackkey-cli"
