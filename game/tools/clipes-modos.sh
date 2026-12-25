#!/usr/bin/env bash
# Refresh only when the silent gameplay footage changes. The game ships the
# finished clips and never needs the site, FFmpeg or a network connection.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
src=${1:-"$root/../Site/Proposta/Modos"}
dest=${2:-"$root/assets/modos"}
mkdir -p "$dest"
for id in defesa infinito escolta treino equipes dominio; do
    ffmpeg -v error -nostdin -threads 1 -filter_threads 1 -y -i "$src/$id.mp4" -an \
        -vf 'fps=30,scale=768:432:in_color_matrix=bt709:out_color_matrix=bt601:flags=lanczos,format=yuvj420p' \
        -c:v mjpeg -q:v 7 -threads 1 -f mjpeg "$dest/$id.mjpg"
done
for id in defesa equipes escolta; do
    cp "$src/$id.webm" "$dest/$id.webm"
done
