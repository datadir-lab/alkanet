#!/usr/bin/env bash
# Installs protoc, which Signal's library needs to build. The download is verified by checksum.
set -euo pipefail

version=32.0
case "$RUNNER_OS-$RUNNER_ARCH" in
  Linux-X64)
    asset=linux-x86_64
    sum=7ca037bfe5e5cabd4255ccd21dd265f79eb82d3c010117994f5dc81d2140ee88 ;;
  Windows-X64)
    asset=win64
    sum=89c178e9f878cb6dd561f677688e1eb2e757cb9ac84ae30b64436bac19646996 ;;
  macOS-*)
    asset=osx-universal_binary
    sum=304d85006d858445192f3579e4ec7da53543e91c7891819b106427c0db109375 ;;
  *)
    echo "No protoc for $RUNNER_OS-$RUNNER_ARCH" >&2
    exit 1 ;;
esac

mkdir -p "$RUNNER_TEMP/protoc"
cd "$RUNNER_TEMP/protoc"
curl -fsSL --retry 3 -o protoc.zip \
  "https://github.com/protocolbuffers/protobuf/releases/download/v$version/protoc-$version-$asset.zip"
echo "$sum  protoc.zip" > sum
if command -v sha256sum > /dev/null; then sha256sum --check sum; else shasum -a 256 --check sum; fi
# Windows runners have no unzip, but their own tar reads zip files.
if command -v unzip > /dev/null; then
  unzip -q protoc.zip
else
  "$SYSTEMROOT/System32/tar.exe" -xf protoc.zip
fi

echo "$RUNNER_TEMP/protoc/bin" >> "$GITHUB_PATH"
