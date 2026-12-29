#!/bin/sh
# Fotos de todas as paginas, sem abrir janela: sh assets/fotos.sh pasta
E="$(dirname "$0")/../target/release/MacTask.exe"; mkdir -p "$1"
timeout 50 "$E" --foto "$1" escuro 0 0+menu 0+busca 2 3 4 5 6 4+dialogo 1+vram 0+estreita 6+estreita &
timeout 50 "$E" --foto "$1" escuro 1 1+nucleos 1+r=gpu0 &
timeout 50 "$E" --foto "$1" claro 0 1+r=disco2 2 5+aviso 6 &
wait
powershell -NoProfile -File "$(dirname "$0")/ver.ps1" "$1"
