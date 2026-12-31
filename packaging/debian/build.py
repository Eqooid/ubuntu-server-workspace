"""Construct and test the private Noble preview from the workspace root."""
import gzip
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import tomllib
import xml.etree.ElementTree as ET

PACKAGE = "ubuntu-server-workspace"
TARGET = "x86_64-unknown-linux-gnu"
HERE = Path(__file__).resolve().parent
DIST = Path("dist")


def output(*args):
    return subprocess.check_output(args, text=True).strip()


def notices(doc):
    metadata = json.loads(output("cargo", "metadata", "--locked",
                                 "--filter-platform", TARGET, "--format-version", "1"))
    parts = [(HERE / "copyright").read_text()]
    for package in metadata["packages"]:
        if package["source"] is None:
            continue
        root = Path(package["manifest_path"]).parent
        parts.append(f'{package["name"]} {package["version"]} — {package["license"]}')
        files = sorted(f for f in root.iterdir()
                       if f.name.upper().startswith(("LICENSE", "COPYRIGHT", "NOTICE", "COPYING")))
        if not any(f.name.startswith("LICENSE") for f in files):
            sys.exit(f"Review missing notices for {root.name}")
        for file in files:
            parts.extend([file.name, file.read_text()])
        if package["name"].startswith("wayland-"):
            for xml in sorted(root.rglob("*.xml")):
                if "tests" in xml.relative_to(root).parts:
                    continue
                notice = ET.parse(xml).findtext("copyright")
                if not notice:
                    sys.exit(f"Review missing protocol notice for {xml.name}")
                parts.extend([xml.name, notice.strip()])

    rust = Path(output("rustc", "--print", "sysroot")) / "share/doc/rust"
    parts.extend([output("rustc", "-V"), (rust / "licenses/MIT.txt").read_text()])
    (doc / "copyright").write_text("\n\n".join(parts))
    library = (rust / "COPYRIGHT-library.html").read_bytes()
    (doc / "rust-COPYRIGHT-library.html.gz").write_bytes(gzip.compress(library, mtime=0))


def stage(root, version):
    release = Path("target/debian") / TARGET / "release"
    for dest in (root / "usr/bin/desktop-session", root / "usr/lib" / PACKAGE / "workspace-home"):
        dest.parent.mkdir(parents=True)
        subprocess.run(["strip", "--strip-unneeded", "-o", dest, release / dest.name], check=True)
        dest.chmod(0o755)

    doc = root / "usr/share/doc" / PACKAGE
    doc.mkdir(parents=True)
    shutil.copyfile("docs/INSTALLATION.md", doc / "INSTALLATION.md")
    (doc / "changelog.gz").write_bytes(gzip.compress(Path("CHANGELOG.md").read_bytes(), mtime=0))
    notices(doc)

    # Debian Installed-Size counts rounded KiB per file and one per directory.
    payload = sorted(root.rglob("*"))
    size = sum(1 if p.is_dir() else (p.stat().st_size + 1023) // 1024 for p in payload)
    control = (HERE / "control.in").read_text()
    (root / "DEBIAN").mkdir()
    (root / "DEBIAN/control").write_text(
        control.replace("@VERSION@", version).replace("@SIZE@", str(size)))
    # dpkg -V uses these traditional checksums for installed file integrity.
    with (root / "DEBIAN/md5sums").open("w") as sums:
        for file in payload:
            if file.is_file():
                digest = hashlib.md5(file.read_bytes(), usedforsecurity=False).hexdigest()
                print(f"{digest}  {file.relative_to(root)}", file=sums)


def checksum(deb):
    return f"{hashlib.sha256(deb.read_bytes()).hexdigest()}  {deb.name}\n"


def main():
    version = tomllib.loads(Path("Cargo.toml").read_text())["workspace"]["package"]["version"]
    name = f"{PACKAGE}_{version}_amd64.deb"
    DIST.mkdir(exist_ok=True)
    deb, sums = DIST / name, DIST / "SHA256SUMS"
    if DIST.is_symlink() or deb.is_symlink() or sums.is_symlink():
        sys.exit("Refusing symlinks in package output paths.")
    if deb.exists() or sums.exists():
        if not (deb.is_file() and sums.is_file() and sums.read_text() == checksum(deb)):
            sys.exit("Preserve existing dist outputs elsewhere before building.")

    with tempfile.TemporaryDirectory(dir=DIST) as tmp:
        work = Path(tmp)
        root = work / "package"
        stage(root, version)
        artifact = work / name
        subprocess.run(["dpkg-deb", "--root-owner-group", "--build", root, artifact], check=True)
        subprocess.run([sys.executable, "-I", "-B", HERE / "test_deb.py", artifact], check=True)
        (work / sums.name).write_text(checksum(artifact))
        artifact.replace(deb)
        (work / sums.name).replace(sums)
    print(sums.read_text(), end="")


if __name__ == "__main__":
    main()
