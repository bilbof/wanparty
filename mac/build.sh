#!/bin/bash
# Builds dist/WAN-Party.dmg: the Mac app, with the wanparty program inside, to send to a friend.
# With --install, also puts it in /Applications, unless you're in a party.
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=15.0 CARGO_PROFILE_RELEASE_STRIP=true RUSTFLAGS="--remap-path-prefix $HOME=/build"
cargo build --release --workspace --locked
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
rm -rf dist/new; mkdir -p dist/new/WANParty.app/Contents/MacOS; N=dist/new/WANParty.app/Contents
xcrun swiftc -O -swift-version 5 -parse-as-library -target arm64-apple-macos15.0 -file-prefix-map "$HOME=/build" mac/*.swift -o $N/MacOS/WANPartyMenu
cp target/release/wanparty $N/MacOS/wanparty
mkdir -p $N/Resources dist/new/WANParty.iconset; $N/MacOS/WANPartyMenu --icon dist/new/WANParty.iconset; iconutil -c icns dist/new/WANParty.iconset -o $N/Resources/WANParty.icns; rm -r dist/new/WANParty.iconset
cat > $N/Info.plist <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleIdentifier</key><string>com.bilbof.wanparty</string>
  <key>CFBundleName</key><string>WAN Party</string>
  <key>CFBundleExecutable</key><string>WANPartyMenu</string>
  <key>CFBundleIconFile</key><string>WANParty</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$V</string>
  <key>NSSupportsAutomaticTermination</key><false/>
  <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
  <key>LSMinimumSystemVersion</key><string>15.0</string>
  <key>CFBundleURLTypes</key><array><dict><key>CFBundleURLName</key><string>WAN Party invite</string><key>CFBundleURLSchemes</key><array><string>wanparty</string></array></dict></array>
  <key>LSUIElement</key><true/>
  <key>NSLocalNetworkUsageDescription</key><string>Used to connect straight to friends in your party.</string>
</dict></plist>
P
codesign --force --sign - $N/MacOS/wanparty; codesign --force --sign - dist/new/WANParty.app; codesign --verify --deep --strict dist/new/WANParty.app
mv dist/new/WANParty.app "dist/new/WAN Party.app"
# Only the disk image is kept: a second copy of the app would get its own firewall question from macOS.
A="dist/new/WAN Party.app"; N="$A/Contents"
# The disk image people get: drag the app into Applications.
T=dist/new/art; mkdir $T; "$N"/MacOS/WANPartyMenu --disk $T; tiffutil -cathidpicheck $T/disk.png $T/disk@2x.png -out $T/disk.tiff 2>/dev/null
rm -f dist/new/WAN-Party.dmg; uvx --quiet --from dmgbuild==1.6.5 dmgbuild -s mac/disk.py -D app="$A" -D art=$T/disk.tiff -D icon="$N"/Resources/WANParty.icns "WAN Party" dist/new/WAN-Party.dmg >/dev/null
hdiutil verify -quiet dist/new/WAN-Party.dmg; mv dist/new/WAN-Party.dmg dist/WAN-Party.dmg
# Only replaced when it changed: macOS can't identify a running game whose file was swapped, so WAN Party would block it.
cmp -s target/release/paintparty dist/paintparty || { cp target/release/paintparty dist/paintparty.new; mv dist/paintparty.new dist/paintparty; }
echo "Built dist/WAN-Party.dmg"

if [ "${1:-}" = --install ]; then
  I="/Applications/WAN Party.app"
  if target/release/wanparty status | grep -q '^Party:'; then echo "You're in a party, so nothing was installed. Leave it first."; exit 1; fi
  osascript -e 'if application id "com.bilbof.wanparty" is running then tell application id "com.bilbof.wanparty" to quit' >/dev/null 2>&1 || true
  ditto "$A" "$I.new"; rm -rf "$I"; mv "$I.new" "$I"; codesign --verify --deep --strict "$I"; echo "Installed $I"
fi
rm -rf dist/new
