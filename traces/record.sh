#!/bin/sh
# Writes the reference traces that the tests compare with, from the C
# game in ../linuxdoom-1.10 and never from the Rust one.
#
#   traces/record.sh <directory> [<scenarios>]
#
# writes demo1.txt, demo2.txt, demo3.txt, flow.txt, save.txt,
# cheats.txt and spawn.txt there, and for each demo and changed WAD in
# <scenarios>/<name> a <name>.txt. See README.
set -eu

[ $# -eq 1 ] || [ $# -eq 2 ] || { echo "usage: $0 <directory> [<scenarios>]" >&2; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$1"
out=$(cd "$1" && pwd)
scenarios=
[ $# -eq 1 ] || scenarios=$(cd "$2" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cp "$here"/../linuxdoom-1.10/*.[ch] "$here"/../linuxdoom-1.10/Makefile \
	"$here"/../linuxdoom-1.10/doom1.wad "$here"/script.c "$work"
cd "$work"
sdl=$(sdl2-config --cflags)
cc -O2 -std=gnu99 -fwrapv -fsigned-char -fno-strict-aliasing -DNORMALUNIX \
	$sdl -c script.c -o script.o
make MUSIC=0 CFLAGS="-O2 -DG_Ticker=T_Ticker" build/d_main.o >/dev/null
make MUSIC=0 LIBS="script.o $(sdl2-config --libs) -lm" >/dev/null 2>&1

# run <name> <demo> <options>: the game leaves through I_Error, with
# status 255, at the end of a timed demo.
run()
{
	name=$1 demo=$2
	shift 2
	status=0
	HOME="$work" DOOMWADDIR="$wads" SDL_VIDEODRIVER=dummy SDL_AUDIODRIVER=dummy \
		build/doom -nosound -nodraw -noblit -timedemo "$demo" \
		-trace "$out/$name.txt" "$@" >"$work/log" 2>&1 || status=$?
	if [ $status -ne 255 ] || [ ! -s "$out/$name.txt" ]; then
		cat "$work/log" >&2
		echo "$name: the game left with status $status" >&2
		exit 1
	fi
}

wads=$work
run demo1 demo1
run demo2 demo2
run demo3 demo3
run flow demo1 -script flow
run save demo3 -script save
run cheats demo1 -script cheats
run spawn demo1 -script spawn

if [ -n "$scenarios" ]; then
	for wads in "$scenarios"/*; do
		name=$(basename "$wads")
		# The game looks for the demo in the current directory.
		cp "$wads/$name.lmp" .
		run "$name" "$name"
	done
fi
