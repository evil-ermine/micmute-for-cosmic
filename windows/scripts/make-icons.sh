#!/usr/bin/env bash
# Regenerates assets/*.ico from the project's microphone glyph. Needs ImageMagick.
set -euo pipefail
cd "$(dirname "$0")/../assets"
make_icon() { # name background capsule outline extra
    local draw=(-fill "$2" -draw 'roundrectangle 8,8 248,248 56,56'
        -fill "$3" -draw 'roundrectangle 96,40 160,156 32,32'
        -fill none -stroke "$4" -strokewidth 16
        -draw 'path "M 70,118 v 10 a 58,58 0 0 0 116,0 v -10 M 128,186 v 30 M 94,216 h 68"')
    convert -size 256x256 xc:none "${draw[@]}" ${5:+-stroke "$2" -strokewidth 44 -draw "$5" -stroke "$6" -strokewidth 20 -draw "$5"} \
        -define icon:auto-resize=256,64,48,40,32,24,20,16 "$1.ico"
}
make_icon app     '#273449' '#72dfb5' '#eef5fa'
make_icon open    '#0f8a5f' '#ffffff' '#ffffff'
make_icon muted   '#273449' '#eef5fa' '#eef5fa' 'line 52,204 204,52' '#ff6b6b'
make_icon stopped '#6b7280' '#d1d5db' '#d1d5db'
make_icon warning '#b45309' '#ffffff' '#ffffff'
convert 'app.ico[0]' app.png
