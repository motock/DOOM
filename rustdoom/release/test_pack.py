"""python3 -m unittest discover -s release"""

import pathlib
import subprocess
import sys
import tempfile
import unittest
import zipfile

import pack

SCRIPT = pathlib.Path(pack.__file__)


class Pack(unittest.TestCase):
    def setUp(self):
        made = tempfile.TemporaryDirectory()
        self.addCleanup(made.cleanup)
        self.dir = pathlib.Path(made.name)
        names = ["rustdoom", "rustdoom-sdl", "rustdoom.exe", "rustdoom-sdl.exe"]
        for name in [*names, *pack.SDL2, "LICENSE-Rust.html", "doom1.wad"]:
            (self.dir / name).write_bytes(name.encode())
        self.top = f"rustdoom-{pack.version()}"

    def names(self, *args):
        with zipfile.ZipFile(pack.pack(*args)) as archive:
            return sorted(archive.namelist())

    def test_the_zip_for_windows_has_sdl2_and_no_wad(self):
        top = f"{self.top}-windows-x86_64/"
        self.assertEqual(
            self.names("windows-x86_64", self.dir, self.dir / "out", self.dir),
            [
                top + "LICENSE-Rust.html",
                top + "LICENSE-SDL2.txt",
                top + "LICENSE-SDL2_mixer.txt",
                top + "LICENSE.txt",
                top + "README.md",
                top + "SDL2.dll",
                top + "SDL2_mixer.dll",
                top + "rustdoom-sdl.exe",
                top + "rustdoom.exe",
            ],
        )

    def test_the_other_zips_have_neither(self):
        top = f"{self.top}-linux-x86_64/"
        self.assertEqual(
            self.names("linux-x86_64", self.dir, self.dir / "out"),
            [
                top + name
                for name in ("LICENSE-Rust.html", "LICENSE.txt", "README.md", "rustdoom", "rustdoom-sdl")
            ],
        )

    def test_a_zip_is_named_by_version_and_platform(self):
        made = pack.pack("macos-arm64", self.dir, self.dir / "out")
        self.assertEqual(made, self.dir / "out" / f"{self.top}-macos-arm64.zip")

    def test_the_programs_can_be_started(self):
        made = pack.pack("macos-arm64", self.dir, self.dir / "out")
        with zipfile.ZipFile(made) as archive:
            modes = {
                entry.filename.split("/")[1]: entry.external_attr >> 16
                for entry in archive.infolist()
            }
        self.assertEqual(modes["rustdoom-sdl"], 0o100755)
        self.assertEqual(modes["README.md"], 0o100644)

    def test_the_licence_is_the_gpl(self):
        made = pack.pack("macos-arm64", self.dir, self.dir / "out")
        with zipfile.ZipFile(made) as archive:
            text = archive.read(f"{self.top}-macos-arm64/LICENSE.txt")
        self.assertIn(b"GNU GENERAL PUBLIC LICENSE", text)

    def test_a_file_that_is_missing_is_an_error_and_makes_no_zip(self):
        (self.dir / "rustdoom-sdl").unlink()
        with self.assertRaises(FileNotFoundError):
            pack.pack("linux-x86_64", self.dir, self.dir / "out")
        self.assertFalse((self.dir / "out").exists())

    def test_a_zip_without_the_rust_licence_is_refused(self):
        (self.dir / "LICENSE-Rust.html").unlink()
        for platform, sdl2 in [("linux-x86_64", None), ("windows-x86_64", self.dir)]:
            with self.assertRaises(FileNotFoundError):
                pack.pack(platform, self.dir, self.dir / "out", sdl2)
        self.assertFalse((self.dir / "out").exists())

    def test_a_program_that_needs_the_visual_c_runtime_is_refused(self):
        (self.dir / "rustdoom.exe").write_bytes(b"..VCRUNTIME140.dll..")
        with self.assertRaisesRegex(ValueError, "rustdoom.exe needs the Visual C"):
            pack.pack("windows-x86_64", self.dir, self.dir / "out", self.dir)

    def test_an_unknown_platform_is_refused(self):
        with self.assertRaisesRegex(ValueError, "beos is none of"):
            pack.pack("beos", self.dir, self.dir / "out")

    def test_sdl2_is_for_windows_alone(self):
        with self.assertRaises(ValueError):
            pack.pack("linux-x86_64", self.dir, self.dir / "out", self.dir)
        with self.assertRaises(ValueError):
            pack.pack("windows-x86_64", self.dir, self.dir / "out")

    def test_the_readme_names_the_zip_of_every_platform(self):
        readme = pack.DOCUMENTS["README.md"].read_text(encoding="utf-8")
        for platform in pack.PLATFORMS:
            self.assertIn(f"`rustdoom-<version>-{platform}.zip`", readme)

    def test_a_tag_is_for_the_version_in_the_manifest(self):
        self.assertEqual(pack.version(f"v{pack.version()}"), pack.version())
        for wrong in ["v999.0.0", pack.version(), "", "v"]:
            with self.assertRaisesRegex(ValueError, "the tag is"):
                pack.version(wrong)

    def test_a_wrong_tag_fails_the_command(self):
        run = subprocess.run(
            [sys.executable, SCRIPT, "version", "v999.0.0"], capture_output=True, text=True
        )
        self.assertEqual(run.returncode, 1)
        self.assertIn("pack.py: the tag is v999.0.0", run.stderr)
        self.assertEqual(run.stdout, "")


if __name__ == "__main__":
    unittest.main()
