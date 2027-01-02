#!/bin/sh
# Writes the reference traces that the tests compare with, from the C
# game in ../linuxdoom-1.10 and never from the Rust one.
#
#   traces/record.sh <directory> [<scenarios>]
#
# writes demo1.txt, demo2.txt, demo3.txt, flow.txt, save.txt,
# cheats.txt, spawn.txt, mix*.txt, music.txt, default.cfg, some.cfg,
# shot.pcx, detail.txt and turn.txt there, and for each demo and changed
# WAD in <scenarios>/<name> a <name>.txt: its trace, or with a script
# named in <scenarios>/<name>/script the frames. See README.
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
	"$here"/../linuxdoom-1.10/doom1.wad "$here"/script.c \
	"$here"/sound.c "$work"
cd "$work"
sdl=$(sdl2-config --cflags)
cc -O2 -std=gnu99 -fwrapv -fsigned-char -fno-strict-aliasing -DNORMALUNIX \
	$sdl -c script.c -o script.o
make MUSIC=0 CFLAGS="-O2 -DG_Ticker=T_Ticker -DS_UpdateSounds=T_UpdateSounds \
	-DI_FinishUpdate=T_FinishUpdate" build/d_main.o build/d_net.o >/dev/null
# sound.c holds both of these.
cc -O2 -std=gnu99 -fwrapv -fsigned-char -fno-strict-aliasing -DNORMALUNIX \
	$sdl -c sound.c -o build/s_sound.o
: >none.c
cc -c none.c -o build/i_sound.o
make MUSIC=0 LIBS="script.o $(sdl2-config --libs) -lm" >/dev/null 2>&1

# play <file> <options>: plays a demo that makes the game write <file>.
# The game leaves through I_Error, with status 255, at the end of a
# timed demo.
play()
{
	file=$1
	shift
	status=0
	HOME="$work" DOOMWADDIR="$wads" SDL_VIDEODRIVER=dummy SDL_AUDIODRIVER=dummy \
		build/doom -noblit "$@" >"$work/log" 2>&1 || status=$?
	if [ $status -ne 255 ] || [ ! -s "$file" ]; then
		cat "$work/log" >&2
		echo "$file: the game left with status $status" >&2
		exit 1
	fi
}

# run <name> <demo> <options>: writes the trace of a demo.
run()
{
	name=$1 demo=$2
	shift 2
	play "$out/$name.txt" -nosound -nodraw -timedemo "$demo" \
		-trace "$out/$name.txt" "$@"
}

# mix <name> <demo> <options>: writes the sound channels of a demo.
mix()
{
	name=$1 demo=$2
	shift 2
	play "$out/$name.txt" -nodraw -timedemo "$demo" \
		-mix "$out/$name.txt" "$@"
}

wads=$work
run demo1 demo1
run demo2 demo2
run demo3 demo3
run flow demo1 -script flow
run save demo3 -script save
run cheats demo1 -script cheats
run spawn demo1 -script spawn
mix mix1 demo1
mix mix2 demo2
mix mix3 demo3
# More channels than i_sound.c has, all as loud as can be.
printf 'snd_channels 16\nsfx_volume 15\n' >loud.cfg
mix mixloud demo1 -config loud.cfg -script volume
play "$out/music.txt" -script music -music "$out/music.txt"
play "$out/default.cfg" -nosound -nodraw -timedemo demo1 -script settings \
	-out "$out/default.cfg"
play "$out/some.cfg" -nosound -nodraw -timedemo demo1 -script settings \
	-out "$out/some.cfg" -config "$here/../rustdoom/tests/settings/some.cfg"

play DOOM00.pcx -nosound -timedemo demo1 -script shot
mv DOOM00.pcx "$out/shot.pcx"
play "$out/detail.txt" -nosound -timedemo demo1 -script detail \
	-frames "$out/detail.txt"
play "$out/turn.txt" -nosound -timedemo demo2 -script turn \
	-frames "$out/turn.txt"

if [ -n "$scenarios" ]; then
	for wads in "$scenarios"/*; do
		name=$(basename "$wads")
		# The game looks for the demo in the current directory.
		cp "$wads/$name.lmp" .
		if [ -f "$wads/script" ]; then
			play "$out/$name.txt" -nosound -timedemo "$name" \
				-script "$(cat "$wads/script")" \
				-frames "$out/$name.txt"
		else
			run "$name" "$name"
		fi
	done
fi
