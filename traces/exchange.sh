#!/bin/sh
# Prints what d_net.c of the C game does with a bad network. The same as
# rustdoom/tests/net/exchange.txt: see README.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cc -O2 -std=gnu99 -fwrapv -fsigned-char -fno-strict-aliasing -DNORMALUNIX \
	-I"$here/../linuxdoom-1.10" "$here/exchange.c" -o "$work/exchange"
for game in first second silence key listener; do
	"$work/exchange" $game
done
