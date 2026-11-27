#!/bin/sh
# Writes the app icons into web/assets/ from the master image and the mark:
#   icon-180.png (apple-touch), icon-192.png, icon-512.png: the painter's head,
#     a square around it, cropped off his raised hand;
#   icon-512-maskable.png: a wider square with void above the head, so a
#     launcher's circle (radius 40%) keeps the whole face and the neck runs off
#     the bottom instead of ending in a cut;
#   favicon-32.png: the dripping G of web/assets/icon.svg, for Safari, which
#     reads no SVG favicon. The SVG stays the favicon everywhere else.
# Needs ImageMagick 7 (`magick`).
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
master="$root/brand/splash/painter.png"
assets="$root/web/assets"
void="#050604"

head() { magick "$master" -crop 420x420+845+0 +repage -resize "$1x$1" -strip "$assets/$2"; }
head 512 icon-512.png
head 192 icon-192.png
head 180 icon-180.png
magick "$master" -background "$void" -gravity north -splice 0x70 +gravity \
  -crop 560x560+775+0 +repage -resize 512x512 -strip "$assets/icon-512-maskable.png"
magick -density 300 -background none "$assets/icon.svg" -resize 32x32 -strip "$assets/favicon-32.png"

# The art is flat cel shading: a 256-colour palette is visually lossless (about
# 43 dB PSNR) and a quarter of the size, which matters for files the service
# worker caches.
for f in icon-180.png icon-192.png icon-512.png icon-512-maskable.png favicon-32.png; do
  if command -v pngquant >/dev/null; then
    pngquant --quality 85-100 --strip --force --output "$assets/$f" "$assets/$f"
  else
    magick "$assets/$f" -dither None -colors 256 "PNG8:$assets/$f"
  fi
  printf '%-22s %s %s\n' "$f" "$(sips -g pixelWidth -g pixelHeight "$assets/$f" | awk '/pixel/ {printf "%s ", $2}')" "$(wc -c < "$assets/$f" | tr -d ' ') bytes"
done
