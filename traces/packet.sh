#!/bin/sh
# Prints the packets of the network game as i_net.c of the C game sends
# and takes them. The same as rustdoom/tests/net/packets.txt: see README.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cc -O2 -std=gnu99 -fwrapv -fsigned-char -fno-strict-aliasing -DNORMALUNIX \
	-I"$here/../linuxdoom-1.10" "$here/packet.c" -o "$work/packet"
"$work/packet" | grep -v '^using\|^len='
