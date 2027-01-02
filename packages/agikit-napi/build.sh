#!/bin/sh
# Builds the native module for the machine this runs on, as packages/agikit-napi/agikit.node
set -eu
cd "$(dirname "$0")/../.."
cargo build -p agikit-napi --release
case "$(uname)" in
  Darwin) library=libagikit_napi.dylib ;;
  *) library=libagikit_napi.so ;;
esac
cp "${CARGO_TARGET_DIR:-target}/release/$library" packages/agikit-napi/agikit.node
