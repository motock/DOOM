# rustdoom

A Rust rewrite of DOOM, following the C source in `../linuxdoom-1.10`.

The aim is a game that behaves exactly like the original: DOOM's demos
are recordings of input only, so they play back correctly only if every
calculation comes out the same. The C game can write its state for every
tic of a demo (`-trace`, see `../linuxdoom-1.10/README.sdl`), and the
traces of the three shareware demos are in `../traces`. The rewrite is
correct when it reproduces them.

## Status

Done, each checked against the C code:

| Module | From | Checked by |
|---|---|---|
| `fixed` | `m_fixed.c` | two million multiplications and divisions give the C results |
| `angle`, `tables` | `tables.c` | tables generated from the C source |
| `random` | `m_random.c` | table generated from the C source |
| `bbox` | `m_bbox.c` | unit tests |
| `wad` | `w_wad.c` | reads the shareware WAD's 1264 lumps |
| `rdata` | `r_data.c` | texture tables and the pixels of all 79 composited textures hash the same as in the running C game |
| `level` | `p_setup.c` | three maps hash the same as the structures in the running C game |
| `render` | `r_main.c`, `r_bsp.c`, `r_segs.c`, `r_plane.c`, `r_draw.c`, `r_sky.c` | 240 views of three maps are pixel for pixel what the C game draws |

The renderer draws walls, floors, ceilings, the sky and see-through
walls. It does not draw things or the weapon yet, which need the play
simulation, and has no low detail mode.

Still to come, in order: the play simulation (checked against the demo
traces), things in the renderer, then menus, status bar, sound and the
SDL2 layer.

## Building and testing

    cargo build
    cargo test

Some tests need the shareware `doom1.wad` (version 1.9), which is not
part of this source. They look in the directory named by `DOOMWADDIR`,
then here and one directory up, and pass with a note when it is absent:

    DOOMWADDIR=/path/to/wads cargo test

There is a small tool for looking into WAD files:

    cargo run -- lumps doom1.wad
    cargo run -- map doom1.wad E1M1
    cargo run -- shot doom1.wad E1M1 e1m1.ppm

The last draws the view from the player's start into a picture file.

## Conventions

- `Fixed` and `Angle` wrap on overflow, as 32-bit integers did in the
  original. Plain `i32` arithmetic would panic in debug builds.
- Pointers between structures have become indices into the lists of the
  `Level` that owns them.
- Original function names are given in the comments (`P_LoadSegs`,
  `FixedDiv`), so each piece can be found in the C.
- `tables_data.rs` and `random_data.rs` are generated from the C source
  and are not edited by hand.
