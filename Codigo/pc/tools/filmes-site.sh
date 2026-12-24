#!/usr/bin/env bash
# Encode the silent RGB frames from 'filme site' or 'filme modos'.
set -euo pipefail
if [[ $# != 3 || ( "$1" != site && "$1" != modos ) ]]; then
    echo "Uso: $0 site|modos pasta-de-captura pasta-de-destino" >&2
    exit 2
fi
src=$2
out=$3
mkdir -p "$out"

frames() {
    if [[ $1 == Sproutless ]]; then
        # Start in motion. Return to the same continuous aerial tracking
        # shot at the seam, without duplicating or dropping a single frame.
        local cut=$((28 * 1920 * 1080 * 3))
        tail -c +$((cut + 1)) "$src/0.rgb"
        cat "$src"/{1..5}.rgb
        head -c "$cut" "$src/0.rgb"
    else
        cat "$src/$1.rgb"
    fi
}

encode() {
    local name=$1 size=$2 small=$3 rate=$4
    local in=(-loglevel error -nostdin -y -threads 1 -filter_threads 1 -f rawvideo
              -pixel_format rgb24 -video_size "$size" -framerate 30 -i pipe:0 -an)
    local color=(-colorspace bt709 -color_trc bt709 -color_primaries bt709 -g 60 -threads 2)
    local grade="format=yuv420p,eq=saturation=1.09:contrast=1.022"
    frames "$name" | ffmpeg "${in[@]}" -vf "scale=out_color_matrix=bt709,$grade" \
        -c:v libx264 "${color[@]}" -preset fast -crf 21 -maxrate "${rate}k" -bufsize "$((rate*2))k" \
        -movflags +faststart "$out/$name.mp4"
    frames "$name" | ffmpeg "${in[@]}" -vf "scale=$small:flags=lanczos:out_color_matrix=bt709,$grade" \
        -c:v libvpx-vp9 "${color[@]}" -row-mt 1 -cpu-used 4 -crf 32 -b:v "$((rate/2))k" "$out/$name.webm"
    echo "$name"
}

if [[ $1 == site ]]; then
    encode Sproutless 1920x1080 1280:720 3600
else
    for id in defesa escolta equipes dominio infinito colheita treino; do
        encode "$id" 1280x720 960:540 2100
    done
fi
