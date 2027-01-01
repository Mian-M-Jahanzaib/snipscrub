#!/usr/bin/env bash
# Fetches Microsoft's ONNX Runtime, which reading text needs, and puts its DLL next to
# where the release builds go. The installer takes it from target/onnxruntime, with its
# licenses. For the checks on GitHub.
set -euo pipefail
cd "$(dirname "$0")/.."

version=1.32.0
hash=aaa1d04fcf86bd31e84b90bc0cbde80e632bd0720dcc5d8ba05c4fe45c09d127
name=onnxruntime-win-x64-$version

curl -fsSL --retry 3 -o "$RUNNER_TEMP/$name.zip" \
  "https://github.com/microsoft/onnxruntime/releases/download/v$version/$name.zip"
echo "$hash  $RUNNER_TEMP/$name.zip" | sha256sum --check --quiet -
mkdir -p target/onnxruntime target/release
# Git Bash's own tar can't open a ZIP file.
/c/Windows/System32/tar.exe -xf "$RUNNER_TEMP/$name.zip" -C target/onnxruntime \
  --strip-components 1 "$name/LICENSE" "$name/ThirdPartyNotices.txt" "$name/lib/onnxruntime.dll"
mv target/onnxruntime/lib/onnxruntime.dll target/onnxruntime/
cp target/onnxruntime/onnxruntime.dll target/release/
