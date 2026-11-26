#!/bin/sh
# Renders web/assets/card.png, the 1200×630 social card, from the page's ?card mode.
# Needs the mock running (make web, then `bun mock.ts` in web/, on :8642) and Google
# Chrome. In card mode the page draws only the splash and never opens the feed, so
# it settles for the screenshot.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
chrome="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
profile=$(mktemp -d)
trap 'rm -rf "$profile"' EXIT
"$chrome" --headless=new --disable-gpu --hide-scrollbars --force-device-scale-factor=1 \
  --user-data-dir="$profile" --window-size=1200,630 --virtual-time-budget=3000 \
  --screenshot="$root/web/assets/card.png" "http://localhost:8642/?card" 2>/dev/null
sips -g pixelWidth -g pixelHeight "$root/web/assets/card.png" | tail -n 2
