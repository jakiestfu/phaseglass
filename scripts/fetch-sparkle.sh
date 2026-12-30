#!/bin/bash
# Pinned upstream binary distribution, shared by the build and signing jobs.
set -euo pipefail
version=2.11.1
digest=d1ab0b72bb04127d1bc3c530a65521a69399149c772d18937e4b5a18a73ade98
dest="${CARGO_TARGET_DIR:-target}/sparkle-$version"
mkdir -p "$dest"
cd "$dest"
if ! echo "$digest  Sparkle.tar.xz" | shasum -a 256 -c - >/dev/null 2>&1; then
  curl --proto '=https' --proto-redir '=https' --fail --silent --show-error --location --retry 3 \
    "https://github.com/sparkle-project/Sparkle/releases/download/$version/Sparkle-$version.tar.xz" -o Sparkle.tar.xz
  echo "$digest  Sparkle.tar.xz" | shasum -a 256 -c - >&2
fi
tar -xJf Sparkle.tar.xz
pwd
