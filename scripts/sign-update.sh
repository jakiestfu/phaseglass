#!/bin/bash
# Sign the final stapled archive, never the earlier submission ZIP.
set -euo pipefail
set +x
: "${SPARKLE_PRIVATE_KEY:?Missing Sparkle key}" "${RUNNER_TEMP:?Missing staging directory}"
: "${SPARKLE_TOOLS:?Missing Sparkle tools}" "${TAG:?Missing release tag}"
[[ "$TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || exit 1
key=$SPARKLE_PRIVATE_KEY
unset SPARKLE_PRIVATE_KEY
work=$(mktemp -d "$RUNNER_TEMP/feed.XXXXXXXX")
prefix="https://github.com/jakiestfu/phaseglass/releases/download/$TAG/"
cp "$RUNNER_TEMP/Phaseglass.zip" "$work/"
if [[ -f "scripts/releases/$TAG.html" ]]; then
  cp "scripts/releases/$TAG.html" "$work/Phaseglass.html"
fi
printf '%s\n' "$key" | "$SPARKLE_TOOLS/generate_appcast" --ed-key-file - \
  --download-url-prefix "$prefix" --embed-release-notes --maximum-deltas 0 "$work"
feed="$work/appcast.xml"
printf '%s\n' "$key" | "$SPARKLE_TOOLS/sign_update" --ed-key-file - --verify "$feed"
signature=$(python3 - "$feed" "$prefix" "${TAG#v}" <<'PY'
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

path, prefix, version = sys.argv[1:]
channel = ET.parse(path).find("channel")
ns = "{http://www.andymatuschak.org/xml-namespaces/sparkle}"
assert channel.findtext(ns + "bundleIdentifier") == "local.phaseglass.optics"
item, = channel.findall("item")
assert item.findtext(ns + "version") == version
archive = Path(path).with_name("Phaseglass.zip")
entry = item.find("enclosure")
assert entry.get("url") == prefix + archive.name
assert int(entry.get("length")) == archive.stat().st_size
print(entry.attrib[ns + "edSignature"])
PY
)
printf '%s\n' "$key" | "$SPARKLE_TOOLS/sign_update" --ed-key-file - --verify "$RUNNER_TEMP/Phaseglass.zip" "$signature"
cp "$feed" "$RUNNER_TEMP/appcast.xml"
