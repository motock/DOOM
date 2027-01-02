#!/usr/bin/env python3
"""Makes the zip files of a release.

    release/pack.py version [tag]
        writes the version in Cargo.toml, and fails when the tag is not
        for that one
    release/pack.py zip <platform> <programs> <output> [<SDL2>]
        puts the programs in the directory <programs> into
        <output>/rustdoom-<version>-<platform>.zip, and for Windows what
        release/sdl2-windows.sh has put into <SDL2>. LICENSE-Rust.html,
        the notices of the Rust standard library, has to lie beside the
        programs.

No WAD file goes into a release: the README says where to put one.
"""

import pathlib
import re
import sys
import time
import zipfile

RUSTDOOM = pathlib.Path(__file__).resolve().parent.parent
PLATFORMS = ("linux-x86_64", "macos-arm64", "windows-x86_64")
PROGRAMS = ("rustdoom", "rustdoom-sdl")
DOCUMENTS = {
    "README.md": RUSTDOOM / "README.md",
    "LICENSE.txt": RUSTDOOM.parent / "LICENSE.TXT",
}
# The standard library is linked into the programs, and its licences ask
# for its notices to go with them.
RUST_NOTICES = "LICENSE-Rust.html"
# What Windows has no package manager for everybody to get.
SDL2 = ("SDL2.dll", "SDL2_mixer.dll", "LICENSE-SDL2.txt", "LICENSE-SDL2_mixer.txt")


def version(tag=None):
    """The version in Cargo.toml, which has to be the one of the tag."""
    manifest = (RUSTDOOM / "Cargo.toml").read_text(encoding="utf-8")
    found = re.search(r'^version = "([^"]+)"$', manifest, re.MULTILINE).group(1)
    if tag is not None and tag != f"v{found}":
        raise ValueError(f"the tag is {tag}, but Cargo.toml has version {found}")
    return found


def contents(platform, programs, sdl2=None):
    """The files of a zip: their names in it, and where they are."""
    if platform not in PLATFORMS:
        raise ValueError(f"{platform} is none of {', '.join(PLATFORMS)}")
    windows = platform.startswith("windows")
    if windows != (sdl2 is not None):
        raise ValueError("SDL2 goes into the zip for Windows, and into no other")
    suffix = ".exe" if windows else ""
    files = {name + suffix: programs / (name + suffix) for name in PROGRAMS}
    files.update(DOCUMENTS)
    files[RUST_NOTICES] = programs / RUST_NOTICES
    if windows:
        files.update({name: sdl2 / name for name in SDL2})
    return files


def pack(platform, programs, output, sdl2=None):
    """Writes a zip and returns its path."""
    files = {
        name: path.read_bytes()
        for name, path in contents(platform, programs, sdl2).items()
    }
    for name, data in files.items():
        # It is not a part of Windows. `-C target-feature=+crt-static`
        # builds a program that does without.
        if name.endswith(".exe") and b"VCRUNTIME140.dll" in data:
            raise ValueError(f"{name} needs the Visual C++ runtime")
    top = f"rustdoom-{version()}-{platform}"
    output.mkdir(parents=True, exist_ok=True)
    target = output / f"{top}.zip"
    with zipfile.ZipFile(target, "w") as archive:
        for name, data in files.items():
            entry = zipfile.ZipInfo(f"{top}/{name}", time.localtime()[:6])
            entry.compress_type = zipfile.ZIP_DEFLATED
            # As a zip from Unix, whose programs can be started.
            entry.create_system = 3
            program = pathlib.PurePath(name).stem in PROGRAMS
            entry.external_attr = (0o100755 if program else 0o100644) << 16
            archive.writestr(entry, data)
    return target


def main(args):
    if args[:1] == ["version"] and len(args) <= 2:
        print(version(*args[1:]))
    elif args[:1] == ["zip"] and len(args) in (4, 5):
        print(pack(args[1], *map(pathlib.Path, args[2:])))
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    try:
        main(sys.argv[1:])
    except (OSError, ValueError) as err:
        sys.exit(f"pack.py: {err}")
