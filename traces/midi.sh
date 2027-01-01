#!/bin/sh
# Writes what the C game's converter from MUS to MIDI makes of the
# music in the shareware WAD: see midi.c.
#
#   traces/midi.sh > rustdoom/tests/demos/midi.txt
set -eu

here=$(cd "$(dirname "$0")" && pwd)
game=$here/../linuxdoom-1.10
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# The part of i_music.c between two of its headings.
sed -n '/^\/\/ MUS TO MIDI$/,/^\/\/ The size of a MIDI file/p' \
	"$game/i_music.c" >"$work/mustomidi.inc"
grep -q '^static byte\* I_MusToMidi(' "$work/mustomidi.inc"

cc -O2 -std=gnu99 -fwrapv -fsigned-char -fno-strict-aliasing \
	-I"$work" -I"$game" "$here/midi.c" -o "$work/midi"
"$work/midi" "$game/doom1.wad"
