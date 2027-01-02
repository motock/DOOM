#!/bin/sh
# cgame.sh <directory>
#
# Builds the C game with the scripts of script.c, as record.sh does, and
# leaves it in the directory as "doom".
set -eu

[ $# -eq 1 ] || { echo "usage: $0 <directory>" >&2; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$1"
out=$(cd "$1" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cp "$here"/../linuxdoom-1.10/*.[ch] "$here"/../linuxdoom-1.10/Makefile \
	"$here"/script.c "$work"
cd "$work"
cc -O2 -std=gnu99 -fwrapv -fsigned-char -fno-strict-aliasing -DNORMALUNIX \
	$(sdl2-config --cflags) -c script.c -o script.o
make MUSIC=0 CFLAGS="-O2 -DG_Ticker=T_Ticker" build/d_main.o build/d_net.o \
	>/dev/null 2>&1
make MUSIC=0 LIBS="script.o $(sdl2-config --libs) -lm" >/dev/null 2>&1
mv build/doom "$out/doom"
