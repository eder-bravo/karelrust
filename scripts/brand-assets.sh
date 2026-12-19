#!/bin/bash
# Use the same masters at all screen densities. Keep the digit native and upright.
set -euo pipefail
cd "$(dirname "$0")/.."
out="$1"
mkdir -p "$out"
src=design/brand
for name in mark beeper goal bag play; do
    rsvg-convert -w 256 -h 256 "$src/karel-$name.svg" -o "$out/karel-$name.png"
done
rsvg-convert -w 256 -h 256 -s "$src/error.css" "$src/karel-beeper.svg" -o "$out/karel-error.png"

# Each platform applies its own launcher mask. macOS expects a pre-shaped tile.
case "${2:-}" in
    android)
        res="$3"
        mkdir -p "$res/drawable-nodpi" "$res/mipmap-anydpi-v26" "$res/values"
        rsvg-convert -w 258 -h 258 --top 87 --left 87 --page-width 432 --page-height 432 \
            "$src/karel-mark.svg" -o "$res/drawable-nodpi/robot.png"
        echo '<resources><color name="tile">#F0ECFF</color></resources>' > "$res/values/colors.xml"
        cat > "$res/mipmap-anydpi-v26/karel.xml" <<'XML'
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@color/tile"/>
    <foreground android:drawable="@drawable/robot"/>
</adaptive-icon>
XML
        ;;
    ios)
        for scale in 2 3; do
            size=$((60*scale))
            rsvg-convert -w "$((48*scale))" -h "$((48*scale))" --left "$((6*scale))" --top "$((6*scale))" \
                --page-width "$size" --page-height "$size" -b '#F0ECFF' "$src/karel-mark.svg" \
                -o "$out/AppIcon60x60@${scale}x.png"
        done
        ;;
    mac)
        work="$3"
        mkdir -p "$work/Karel.iconset"
        {
            echo '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><rect x="5" y="5" width="90" height="90" rx="21" fill="#F0ECFF" stroke="#D9D2FF" stroke-width="0.7"/><g transform="translate(13 13) scale(.74)">'
            sed '1d;$d' "$src/karel-mark.svg"
            echo '</g></svg>'
        } > "$work/tile.svg"
        for base in 16 32 128 256 512; do
            for scale in 1 2; do
                suffix=""
                if [[ $scale == 2 ]]; then suffix="@2x"; fi
                rsvg-convert -w "$((base*scale))" -h "$((base*scale))" "$work/tile.svg" \
                    -o "$work/Karel.iconset/icon_${base}x${base}${suffix}.png"
            done
        done
        iconutil -c icns -o "$out/Karel.icns" "$work/Karel.iconset"
        ;;
esac
