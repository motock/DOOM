# To do, beyond finishing the port

Ideas from the review of January 2027. None of these is part of the
port plan; they are for afterwards, or for when one looks like fun.

## Fixes and upkeep

- [ ] Split the files over 1,000 lines along the C files they came
      from: `render.rs` (`r_main`, `r_bsp`, `r_segs`, `r_plane`,
      `r_draw`), `play/map.rs` (`p_map`, `p_maputl`), `game.rs`,
      `menu.rs`, `intermission.rs`, `status_bar.rs`, `automap.rs`.
      The generated tables stay as they are.
- [ ] A script that records a demo on the C game and puts its trace
      into `tests/demos`, so that a new check is one command.
- [ ] Keep a fuzzing harness in the repository: mutated WAD lumps,
      save files and demos against a debug build.
- [ ] In the C game: mark the 64-bit save format in its version
      string, clear `tracer` on load, check the save buffer before
      writing, bound the MUS and MIDI parsing by the lump's size, and
      stop WASD from moving the player while a cheat code is typed.

## Optimizations (as an exercise; nothing is slow)

The simulation plays DEMO1 about 650 times faster than real time, so
only the renderer has anything to gain.

- [x] A benchmark first: frames a second of a demo, with
      `rustdoom timedemo`.
- [ ] Draw walls in parallel by screen column.
- [ ] SIMD for the spans of floors and ceilings.
- [ ] Fewer allocations per frame in the renderer.

## New features

- [ ] Rewind and instant replay: snapshot the world every few tics.
- [ ] The simulation as a headless library, for bots, automatic map
      testing or a reinforcement-learning environment.
- [ ] A WebAssembly build that runs in a browser.
- [ ] High resolution and widescreen, with the simulation unchanged.
- [ ] Interpolated frames between tics, for smooth motion at 60 fps
      and above.
- [ ] Demo tools: scrub through a demo, compare two traces, show on
      the map where two runs part.
- [ ] An OPL synthesizer in Rust as a second music backend.
- [ ] Boom-compatible maps (the larger step after vanilla mods).
