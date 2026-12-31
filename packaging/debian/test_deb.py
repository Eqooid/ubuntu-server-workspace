"""Inspect a trusted, locally built archive. No package installation or display."""
import gzip
import io
from pathlib import Path
import re
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import unittest

NAME = "ubuntu-server-workspace"
CLI = Path("usr/bin/desktop-session")
HOME = Path("usr/lib") / NAME / "workspace-home"
DOC = Path("usr/share/doc") / NAME
VERSION = tomllib.loads(Path("Cargo.toml").read_text())["workspace"]["package"]["version"]


def output(*args):
    return subprocess.check_output(args, text=True).strip()


class PackageTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        tmp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(tmp.cleanup)
        cls.root = Path(tmp.name)
        subprocess.run(["dpkg-deb", "--extract", DEB, cls.root], check=True)

    def test_identity_and_version(self):
        self.assertEqual(DEB.name, f"{NAME}_{VERSION}_amd64.deb")
        for key, value in {"Package": NAME, "Version": VERSION, "Architecture": "amd64"}.items():
            self.assertEqual(output("dpkg-deb", "-f", DEB, key), value)
        self.assertEqual(output(self.root / CLI, "--version"), f"desktop-session {VERSION}")
        self.assertIn("desktop-session", output(self.root / CLI, "--help"))
        self.assertIn(f"## {VERSION} ", Path("CHANGELOG.md").read_text())

    def test_only_expected_files_and_modes(self):
        files = {CLI: 0o755, HOME: 0o755, DOC / "copyright": 0o644,
                 DOC / "INSTALLATION.md": 0o644, DOC / "changelog.gz": 0o644,
                 DOC / "rust-COPYRIGHT-library.html.gz": 0o644}
        control = {Path("control"): 0o644, Path("md5sums"): 0o644}
        for flag, expected in [("--ctrl-tarfile", control), ("--fsys-tarfile", files)]:
            dirs = {parent for path in expected for parent in path.parents}
            data = subprocess.check_output(["dpkg-deb", flag, DEB])
            with tarfile.open(fileobj=io.BytesIO(data)) as archive:
                self.assertCountEqual(map(Path, archive.getnames()), dirs | expected.keys())
                size = 0
                for item in archive:
                    path = Path(item.name)
                    self.assertEqual((item.uid, item.gid), (0, 0), path)
                    self.assertTrue(item.isdir() if path in dirs else item.isfile(), path)
                    self.assertEqual(item.mode, expected.get(path, 0o755), path)
                    if path == Path("md5sums"):
                        subprocess.run(["md5sum", "--check", "--strict", "--quiet"],
                                       input=archive.extractfile(item).read(), cwd=self.root, check=True)
                    if path != Path("."):
                        size += 1 if item.isdir() else (item.size + 1023) // 1024
        self.assertEqual(output("dpkg-deb", "-f", DEB, "Installed-Size"), str(size))

    def test_documentation_and_private_data(self):
        doc = self.root / DOC
        self.assertEqual((doc / "INSTALLATION.md").read_bytes(), Path("docs/INSTALLATION.md").read_bytes())
        self.assertEqual(gzip.decompress((doc / "changelog.gz").read_bytes()), Path("CHANGELOG.md").read_bytes())
        notices = (doc / "copyright").read_text()
        for text in ["smithay-client-toolkit", "tiny-skia", "UNICODE LICENSE", "wayland.xml"]:
            self.assertIn(text, notices)
        for file in self.root.rglob("*"):
            if file.is_file():
                data = file.read_bytes()
                if file.suffix == ".gz":
                    data = gzip.decompress(data)
                for marker in [b"/home/", b"PRIVATE KEY-----", b"benchmark-results/",
                               b"t11-audit.", b"ghp_", b"AKIA", b"CARGO_REGISTRY_TOKEN="]:
                    self.assertFalse(marker in data, f"Review {file.name} for private data")

    def test_dependencies_and_native_binaries(self):
        depends = output("dpkg-deb", "-f", DEB, "Depends").split(", ")
        required = {"sway", "foot", "fonts-dejavu-core", "systemd", "libpam-systemd", "udev"}
        common = {"libgcc_s.so.1", "libc.so.6", "ld-linux-x86-64.so.2"}
        for path, libraries in [(CLI, common), (HOME, common | {"libm.so.6", "libxkbcommon.so.0"})]:
            binary = self.root / path
            self.assertIn("elf64-x86-64", output("objdump", "-f", binary))
            self.assertNotRegex(output("readelf", "-S", binary), r"\.debug_info|\.symtab")
            dynamic = output("readelf", "-d", binary)
            self.assertNotRegex(dynamic, r"RPATH|RUNPATH")
            self.assertEqual(set(re.findall(r"Shared library: \[(.*?)\]", dynamic)), libraries)
            self.assertNotIn("not found", output("ldd", binary))
            # Check the target system's Debian shlibs records even without dpkg-dev.
            for soname in libraries:
                owner = output("dpkg-query", "-S", f"/usr/lib/x86_64-linux-gnu/{soname}").split(": ")[0]
                records = output("dpkg-query", "--control-show", owner, "shlibs").splitlines()
                prefix = soname.replace(".so.", " ") + " "
                matches = [row.removeprefix(prefix) for row in records if row.startswith(prefix)]
                self.assertEqual(len(matches), 1, soname)
                required.add(matches[0])
        self.assertCountEqual(depends, required)
        for key in ["Recommends", "Pre-Depends", "Conflicts", "Replaces"]:
            self.assertEqual(output("dpkg-deb", "-f", DEB, key), "")


if __name__ == "__main__":
    DEB = Path(sys.argv.pop(1))
    unittest.main(verbosity=2)
