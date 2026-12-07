#!/bin/sh
set -eu

repo=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd -P)
cd "$repo"

case "$(uname -s):$(uname -m)" in
    Darwin:arm64) target=aarch64-apple-darwin ;;
    Darwin:x86_64) target=x86_64-apple-darwin ;;
    *) printf '%s\n' 'Run this script on macOS.' >&2; exit 1 ;;
esac

target_dir=${CARGO_TARGET_DIR:-"$repo/target"}
CARGO_TARGET_DIR="$target_dir" \
    MACOSX_DEPLOYMENT_TARGET=13.0 \
    CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_STRIP=none \
    CARGO_PROFILE_RELEASE_STRIP=none \
    cargo build --locked --release --target "$target"

package_id=$(cargo pkgid --locked)
version=${package_id##*#}
version=${version##*@}
revision=$(git rev-parse HEAD)
build_number=$(git rev-list --count HEAD)
bundle="${1:-$repo/dist}/Zero Terminal.app"
contents="$bundle/Contents"

mkdir -p "$contents/MacOS" "$contents/Resources"
install -m 755 "$target_dir/$target/release/zero-terminal" "$contents/MacOS/zero-terminal"
install -m 644 assets/ZeroTerminal.icns "$contents/Resources/ZeroTerminal.icns"
cat > "$contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDisplayName</key>
    <string>Zero Terminal</string>
    <key>CFBundleExecutable</key>
    <string>zero-terminal</string>
    <key>CFBundleIconFile</key>
    <string>ZeroTerminal.icns</string>
    <key>CFBundleIdentifier</key>
    <string>io.github.zjl1985.zero-terminal</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>Zero Terminal</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>$version</string>
    <key>CFBundleVersion</key>
    <string>$build_number</string>
    <key>LSMinimumSystemVersion</key>
    <string>13.0</string>
    <key>SourceCommit</key>
    <string>$revision</string>
</dict>
</plist>
EOF

plutil -lint "$contents/Info.plist"
codesign --force --sign - "$bundle"
codesign --verify --strict "$bundle"
printf '%s\n' "$bundle"
