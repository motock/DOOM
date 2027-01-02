#!/bin/sh
# duel.sh [<tics>]
#
# Lets two C games play each other on this machine, over UDP, and
# compares their traces: every tic has to be the same in both. Takes as
# long as the tics (350 unless told otherwise, 35 in a second) and a few
# seconds to build the game.
set -eu

tics=${1:-350}
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
"$here/cgame.sh" "$work"

# node <number> <port> <port of the other>: starts a game. It is ended
# when it does not end by itself, and plays two seconds more than is
# compared: the one that ends first tells the other so.
node()
{
	HOME="$work" DOOMWADDIR="$here/../linuxdoom-1.10" \
		SDL_VIDEODRIVER=dummy timeout $((tics/35 + 30)) \
		"$work/doom" -config "$work/$1.cfg" -nosound -warp 1 1 \
		-deathmatch -net "$1" "127.0.0.1:$3" -port "$2" \
		-script duel -tics $((tics + 70)) \
		-trace "$work/$1.txt" >"$work/$1.log" 2>&1 || true
}
node 1 5051 5052 &
node 2 5052 5051
wait

for n in 1 2; do
	head -n "$tics" "$work/$n.txt" >"$work/$n" || true
	if [ "$(wc -l <"$work/$n")" -ne "$tics" ]; then
		tail -5 "$work/$n.log" >&2
		echo "player $n did not get to tic $tics" >&2
		exit 1
	fi
done
cmp "$work/1" "$work/2"
echo "$tics tics the same in both games"
