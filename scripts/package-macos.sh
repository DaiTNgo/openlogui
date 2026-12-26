#!/usr/bin/env bash
# Packages openlogui.app for macOS with `nsh package`, and notarizes it if asked.
#
#   scripts/package-macos.sh                        for this Mac, signed ad hoc
#   scripts/package-macos.sh --run                  any other flag goes to `nsh package`
#   scripts/package-macos.sh --arch universal \
#       --sign "Developer ID Application: NAME (TEAMID)" --notarize PROFILE
#
# PROFILE is a keychain profile made once with `xcrun notarytool store-credentials PROFILE`.
# The app goes to crates/log_nsh/.nsh/out (or -o DIR). Agents run this through
# scripts/agent-cargo.sh.
#
# Why not `nsh package` alone: nsh 0.11.0 links quickjs-jit-stdlib, which asks for the
# `sha2` feature of `rsa`. russh needs rsa 0.10.0, which has no such feature any more (it is
# always on), so Cargo finds no version for both. This gives Cargo a copy of the same rsa
# with an empty `sha2` feature, under the git-ignored .nsh/. Once a plain
# `nsh package --target macos` works, delete the "rsa patch" part.
set -euo pipefail

app="$(cd "$(dirname "$0")/../crates/log_nsh" && pwd)"
work="$app/.nsh"
out="$work/out"
sign="-"
notary=""
args=()
while [ $# -gt 0 ]; do
  case "$1" in
    -h|--help) sed -n '2,11s/^# \{0,1\}//p' "$0"; exit 0 ;;
    --sign|--notarize|-o|--out)
      [ $# -ge 2 ] || { echo "package-macos: $1 needs a value" >&2; exit 2; }
      case "$1" in
        --sign) sign="$2" ;;
        --notarize) notary="$2" ;;
        *) mkdir -p "$2"; out="$(cd "$2" && pwd)" ;;
      esac
      shift 2 ;;
    *) args+=("$1"); shift ;;
  esac
done
if [ -n "$notary" ] && [[ "$sign" != "Developer ID Application:"* ]]; then
  echo "package-macos: --notarize needs --sign \"Developer ID Application: NAME (TEAMID)\"" >&2
  exit 2
fi

mkdir -p "$work/.cargo"

# --- rsa patch -------------------------------------------------------------------------
# The rsa that Cargo.lock names, from Cargo's own cache (downloaded if it is not there).
rm -f "$work/.cargo/config.toml"
rsa="$(cd "$app" && cargo metadata --locked --format-version 1 | python3 -c '
import json, os, sys
print(next(os.path.dirname(p["manifest_path"]) for p in json.load(sys.stdin)["packages"] if p["name"] == "rsa"))')"
rm -rf "$work/patch/rsa"
mkdir -p "$work/patch"
cp -R "$rsa" "$work/patch/rsa"
chmod -R u+w "$work/patch/rsa"
python3 - "$work/patch/rsa/Cargo.toml" <<'PY'
import re, sys
path = sys.argv[1]
text = open(path).read()
features = re.search(r"^\[features\]\n(.*?)(?=^\[|\Z)", text, re.M | re.S)
if not features:
    sys.exit("package-macos: rsa has no [features] table: look at the patch again")
if not re.search(r"^sha2 *=", features.group(1), re.M):
    text = text.replace("[features]\n", "[features]\nsha2 = []\n", 1)
open(path, "w").write(text + "\n[workspace]\n")
PY
cat > "$work/.cargo/config.toml" <<TOML
[patch.crates-io]
rsa = { path = "$work/patch/rsa" }
TOML
# With the patch, the build drops rsa's source from the app's Cargo.lock: put it back.
lock="$(mktemp)"
cp "$app/Cargo.lock" "$lock"
trap 'cp "$lock" "$app/Cargo.lock"; rm -f "$lock"' EXIT
# ---------------------------------------------------------------------------------------

# From .nsh: Cargo reads the patch from the folder it runs in, and nsh keeps ours.
cd "$work"
nsh package "$app" --target macos --sign "$sign" -o "$out" ${args[@]+"${args[@]}"}

if [ -n "$notary" ]; then
  bundle="$out/openlogui.app"
  version="$(plutil -extract CFBundleShortVersionString raw "$bundle/Contents/Info.plist")"
  zip="$out/openlogui-$version-macos.zip"
  # notarytool can exit 0 on a refused app; stapler then fails, which stops here.
  ditto -c -k --keepParent "$bundle" "$zip"
  xcrun notarytool submit "$zip" --keychain-profile "$notary" --wait
  xcrun stapler staple "$bundle"
  spctl --assess --type execute --verbose "$bundle"
  # Again, now with the ticket inside: this is the file to publish.
  rm -f "$zip"
  ditto -c -k --keepParent "$bundle" "$zip"
  echo "To publish: $zip"
fi
