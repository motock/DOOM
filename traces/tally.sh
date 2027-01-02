#!/bin/sh
# Lets one player of a network game leave a level in the C game, and
# looks that the tally of the team comes. The shareware WAD has to do.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
"$here/cgame.sh" "$work"

HOME="$work" DOOMWADDIR="$here/../linuxdoom-1.10" SDL_VIDEODRIVER=dummy \
	timeout 60 "$work/doom" -config "$work/cfg" -nosound -warp 1 1 \
	-net 1 -port 5057 -script tally >"$work/log" 2>&1 || true
tail -1 "$work/log"
tail -1 "$work/log" | grep -q tallied
