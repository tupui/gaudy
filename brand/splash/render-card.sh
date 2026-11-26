#!/bin/sh
# Renders brand/splash/card.png, the 1200×630 social card, from the study's ?card mode.
# Needs the brand server running (the "brand" launch config, or:
#   python3 -m http.server 8651 --bind 127.0.0.1 --directory brand
# ) and Google Chrome. The study loads no live drop in card mode, so the page settles.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
chrome="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
profile=$(mktemp -d)
trap 'rm -rf "$profile"' EXIT
"$chrome" --headless=new --disable-gpu --hide-scrollbars --force-device-scale-factor=1 \
  --user-data-dir="$profile" --window-size=1200,630 --virtual-time-budget=3000 \
  --screenshot="$here/card.png" "http://localhost:8651/splash/?card" 2>/dev/null
sips -g pixelWidth -g pixelHeight "$here/card.png" | tail -n 2
