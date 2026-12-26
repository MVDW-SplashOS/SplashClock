#!/bin/sh
# A picture of the icon and of every face in every size, with 24 and 12 hours;
# stops at a mistake in the script.
# usage: widget.sh DIR [path to splash-shell]
set -eu
out=$1 shell=${2:-splash-shell}
data=$(cd "$(dirname "$0")/../data" && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$out"
cp "$data/live/main.rhai" "$tmp/"
cp "$data/com.splashos.Clock-face.svg" "$tmp/face.svg"
"$shell" --preview "$tmp/main.rhai" "$out/icon.png"
at=$(($(date +%s) + 3600))
# how often each is drawn: often only when the second hand glides, and the face has one
for face in classic numerals minimal rings digital flip words; do
    for smooth in false true; do
        echo "{ \"faces\": { \"small\": \"$face\" }, \"smooth\": $smooth }" > "$tmp/data.json"
        fps=$("$shell" --preview "$tmp/main.rhai" "$out/small-$face-smooth-$smooth.png" --widget small --data "$tmp/data.json" 2>&1)
        case $smooth-$face in true-digital) want=10 ;; false-* | *-flip | *-words) want=1 ;; *) want=20 ;; esac
        [ "$fps" = "fps $want" ] || { echo "$face, smooth $smooth: $fps, not $want"; exit 1; }
    done
done
for size in small medium large; do
    # before Clock ever ran
    "$shell" --preview "$tmp/main.rhai" "$out/$size-nothing.png" --widget $size
    for face in classic numerals minimal digital flip rings words; do
        for h24 in true false; do
            cat > "$tmp/data.json" <<END
{ "h24": $h24, "faces": { "$size": "$face" }, "alarms": [ { "at": $at, "time": "7:30", "name": "Work" } ],
  "worlds": [ { "name": "Tokyo", "offsets": [[0, 32400]] }, { "name": "New York", "offsets": [[0, -18000]] }, { "name": "Port Moresby", "offsets": [[0, 36000]] } ] }
END
            "$shell" --preview "$tmp/main.rhai" "$out/$size-$face-$h24.png" --widget $size --data "$tmp/data.json"
        done
    done
done
