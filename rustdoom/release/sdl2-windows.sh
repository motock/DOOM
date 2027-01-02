#!/usr/bin/env bash
# Gets what the game needs of SDL2 and SDL2_mixer on Windows (x86-64)
# into a directory: the libraries to link with, those to run with and
# their licences.
#
#     release/sdl2-windows.sh <directory>
#
# They are the builds of the SDL project, each known by its SHA-256.
set -euo pipefail

SDL2=2.32.10
SDL2_SHA256=af347939395a58b365846aaea27391e69f9ec9d4dd650d6ac40802159b418a6e
MIXER=2.8.2
MIXER_SHA256=13d7def40e7e3400c930c0d45df5b14e70c5ca75817232812f24b6e85577b37b

if [ $# -ne 1 ]; then
    echo "usage: $0 <directory>" >&2
    exit 2
fi
mkdir -p "$1"
cd "$1"

# extract <zip> <directory>: Git for Windows has no unzip, but the
# runners have 7-Zip and Windows has a tar that reads zip files.
extract() {
    if command -v unzip >/dev/null; then
        unzip -q "$1" -d "$2"
    elif command -v 7z >/dev/null; then
        7z x -bso0 -bsp0 "-o$2" "$1"
    else
        "${SYSTEMROOT:-/c/Windows}/System32/tar.exe" -xf "$1" -C "$2"
    fi
}

# get <library> <file> <SHA-256> <address>
get() {
    curl -sSfL --retry 3 -o "$2" "$4/$2"
    echo "$3  $2" | sha256sum -c -
    mkdir unpacked
    extract "$2" unpacked
    cp unpacked/*/lib/x64/"$1".lib unpacked/*/lib/x64/"$1".dll .
    cp unpacked/*/LICENSE.txt "LICENSE-$1.txt"
    rm -r unpacked "$2"
}

GITHUB=https://github.com/libsdl-org
get SDL2 "SDL2-devel-$SDL2-VC.zip" "$SDL2_SHA256" \
    "$GITHUB/SDL/releases/download/release-$SDL2"
get SDL2_mixer "SDL2_mixer-devel-$MIXER-VC.zip" "$MIXER_SHA256" \
    "$GITHUB/SDL_mixer/releases/download/release-$MIXER"
