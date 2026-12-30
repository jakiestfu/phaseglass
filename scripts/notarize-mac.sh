#!/bin/bash
# Used only on an ephemeral GitHub-hosted macOS runner. The signing step and
# the Apple submission step receive different secrets.
set -euo pipefail
set +x
umask 077
: "${RUNNER_TEMP:?Missing runner temp directory}" "${APPLE_TEAM_ID:?Missing Apple team}"
[[ "$APPLE_TEAM_ID" =~ ^[A-Z0-9]{10}$ ]] || exit 1
app="$RUNNER_TEMP/product/Phaseglass.app"
archive="$RUNNER_TEMP/Phaseglass.zip"

verify_signature() {
  codesign --verify --strict --deep --verbose=2 "$1"
  local info
  info=$(codesign -dv --verbose=4 "$1" 2>&1)
  grep -Fxq "TeamIdentifier=$APPLE_TEAM_ID" <<<"$info"
  grep -Fq 'Authority=Developer ID Application:' <<<"$info"
  grep -Fq '(runtime)' <<<"$info"
  grep -q '^Timestamp=' <<<"$info"
}

sign() (
  : "${APPLE_CERTIFICATE_BASE64:?Missing Developer ID certificate}" "${APPLE_CERTIFICATE_PASSWORD:?Missing PKCS12 password}"
  local work keychain password identity
  work=$(mktemp -d "$RUNNER_TEMP/signing.XXXXXXXX")
  keychain="$work/signing.keychain-db"
  trap 'security delete-keychain "$keychain" >/dev/null 2>&1 || true; rm -f "$work/identity.p12"' EXIT
  password=$(openssl rand -hex 32)
  printf '%s' "$APPLE_CERTIFICATE_BASE64" | base64 -D > "$work/identity.p12"
  security create-keychain -p "$password" "$keychain"
  security unlock-keychain -p "$password" "$keychain"
  # codesign also resolves identities via the user search list, even when
  # find-identity succeeds with an explicit path. This job has its own VM.
  security list-keychains -d user -s "$keychain"
  security import "$work/identity.p12" -k "$keychain" -P "$APPLE_CERTIFICATE_PASSWORD" -T /usr/bin/codesign
  rm -f "$work/identity.p12"
  unset APPLE_CERTIFICATE_BASE64 APPLE_CERTIFICATE_PASSWORD
  security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$password" "$keychain" >/dev/null
  identity=$(security find-identity -v -p codesigning "$keychain" |
    awk -v team="($APPLE_TEAM_ID)" '/"Developer ID Application: / && index($0, team) {print $2}')
  [[ "$identity" =~ ^[[:xdigit:]]{40}$ ]] || { echo "Expected one valid Developer ID Application identity for this team." >&2; exit 1; }
  # Re-sign nested Sparkle code inside-out with our team before sealing the app.
  local framework="$app/Contents/Frameworks/Sparkle.framework" component
  for component in XPCServices/Downloader.xpc XPCServices/Installer.xpc Autoupdate Updater.app; do
    codesign --force --sign "$identity" --options runtime --timestamp "$framework/Versions/B/$component"
  done
  codesign --force --sign "$identity" --options runtime --timestamp "$framework"
  codesign --force --sign "$identity" --options runtime --timestamp "$app"
  verify_signature "$app"
)

notarize() {
  : "${APPLE_ID:?Missing Apple account email}" "${APPLE_APP_PASSWORD:?Missing app-specific password}"
  local result="$RUNNER_TEMP/notary-result.json"
  verify_signature "$app"
  ditto -c -k --norsrc --keepParent "$app" "$RUNNER_TEMP/submission.zip"
  xcrun notarytool submit "$RUNNER_TEMP/submission.zip" \
    --apple-id "$APPLE_ID" --team-id "$APPLE_TEAM_ID" --password "$APPLE_APP_PASSWORD" \
    --wait --timeout 45m --no-progress --output-format json > "$result"
  unset APPLE_APP_PASSWORD APPLE_ID
  jq '{id,status,message}' "$result"
  jq -e '.status == "Accepted"' "$result" >/dev/null
  xcrun stapler staple "$app"
  ditto -c -k --norsrc --zlibCompressionLevel 9 --keepParent "$app" "$archive"
  ditto -x -k "$archive" "$RUNNER_TEMP/verified"
  local final="$RUNNER_TEMP/verified/Phaseglass.app"
  verify_signature "$final"
  xcrun stapler validate "$final"
  spctl --assess --type execute --verbose=4 "$final"
  (cd "$RUNNER_TEMP" && shasum -a 256 Phaseglass.zip > Phaseglass.zip.sha256)
}

case "${1:-}" in
  sign) sign ;;
  notarize) notarize ;;
  *) echo "Usage: $0 sign|notarize" >&2; exit 2 ;;
esac
