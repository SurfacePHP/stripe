#!/bin/bash
# Build the Swift bridge outside the app, then sign a separate copy of the bundle.
set -euo pipefail
source_app="${1:?Pass a SurfacePHP .app bundle}"
output="${2:?Pass a new destination .app path}"
[[ -f "$source_app/Info.plist" && -f "$source_app/surface" && "$output" == *.app && ! -e "$output" ]]
sdk="$(/usr/libexec/PlistBuddy -c 'Print :DTPlatformName' "$source_app/Info.plist" 2>/dev/null || true)"
if [[ -z "$sdk" ]]; then
    sdk="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleSupportedPlatforms:0' "$source_app/Info.plist" | tr '[:upper:]' '[:lower:]')"
fi
case "$sdk" in
    iphonesimulator) identity="-"; signing=() ;;
    iphoneos)
        identity="${APPLE_SIGN_IDENTITY:?Set the signing identity}"
        signing=(--entitlements "${APPLE_ENTITLEMENTS:?Set entitlements matching the embedded profile}")
        [[ -f "$source_app/embedded.mobileprovision" ]]
        ;;
    *) echo "Unsupported SDK: $sdk" >&2; exit 1 ;;
esac
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
dir="$(cd "$(dirname "$0")" && pwd)"
cp "$dir/project.yml" "$dir/Presenter.swift" "$work/"
(
    cd "$work"
    xcodegen generate
    xcodebuild -project SurfaceStripe.xcodeproj -scheme SurfaceStripe -configuration Release \
        -sdk "$sdk" -derivedDataPath "$work/build" CODE_SIGNING_ALLOWED=NO ONLY_ACTIVE_ARCH=NO build
)
products="$work/build/Build/Products/Release-$sdk"
app="$work/SurfacePHP.app"
ditto "$source_app" "$app"
mkdir -p "$app/Frameworks"
bridge="$app/Frameworks/SurfaceStripe.framework"
ditto "$products/SurfaceStripe.framework" "$bridge"
for bundle in "$products"/*.bundle; do
    if [[ -d "$bundle" ]]; then ditto "$bundle" "$app/$(basename "$bundle")"; fi
done
codesign --force --sign "$identity" "$bridge"
codesign --force --sign "$identity" ${signing[@]+"${signing[@]}"} "$app"
codesign --verify --deep --strict "$app"
ditto "$app" "$output"
