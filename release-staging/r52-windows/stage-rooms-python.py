#!/usr/bin/env python3
"""Build the isolated Windows x64 generator dependency tree; no runner Python in the ZIP."""
import argparse
import hashlib
import json
import os
import shutil
import stat
import subprocess
import tempfile
import zipfile
from pathlib import Path, PurePosixPath

ARTIFACTS = [
    ("CPython", "3.12.10", "https://www.python.org/ftp/python/3.12.10/python-3.12.10-embed-amd64.zip", "4acbed6dd1c744b0376e3b1cf57ce906f9dc9e95e68824584c8099a63025a3c3"),
    ("NumPy", "2.3.5", "https://files.pythonhosted.org/packages/2d/57/8aeaf160312f7f489dea47ab61e430b5cb051f59a98ae68b7133ce8fa06a/numpy-2.3.5-cp312-cp312-win_amd64.whl", "86945f2ee6d10cdfd67bcb4069c1662dd711f7e2a4343db5cecec06b87cf31aa"),
    ("SciPy", "1.17.0", "https://files.pythonhosted.org/packages/92/ce/672ed546f96d5d41ae78c4b9b02006cedd0b3d6f2bf5bb76ea455c320c28/scipy-1.17.0-cp312-cp312-win_amd64.whl", "0937a0b0d8d593a198cededd4c439a0ea216a3f36653901ea1f3e4be949056f8"),
]
def digest(file):
    with file.open("rb") as handle:
        return hashlib.file_digest(handle, "sha256").hexdigest()
def unpack(archive_path, destination):
    with zipfile.ZipFile(archive_path) as archive:
        for member in archive.infolist():
            path = PurePosixPath(member.filename)
            if not path.parts or path.is_absolute() or ".." in path.parts or "\\" in member.filename or ":" in member.filename or stat.S_ISLNK(member.external_attr >> 16):
                raise ValueError(f"Invalid archive member: {member.filename}")
            if path.parts[0].endswith(".data"):
                raise ValueError(f"Wheel needs an installation mapping: {member.filename}")
            if member.is_dir():
                continue
            target = destination.joinpath(*path.parts)
            target.parent.mkdir(parents=True, exist_ok=True)
            with archive.open(member) as source, target.open("xb") as output:
                shutil.copyfileobj(source, output)
def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=False)
    packages = args.output / "site-packages"
    with tempfile.TemporaryDirectory() as tmp:
        for name, version, url, sha256 in ARTIFACTS:
            archive = Path(tmp) / url.split("/")[-1]
            curl = "curl.exe" if os.name == "nt" else "curl"
            subprocess.run([curl, "--proto", "=https", "--proto-redir", "=https", "-fLsS", "--retry", "4", "--max-time", "180", "-o", str(archive), url], check=True)
            if digest(archive) != sha256:
                raise ValueError(f"SHA256 mismatch: {name} {version}")
            unpack(archive, args.output if name == "CPython" else packages)
    # Keep Python isolated from host installation, user-site and PYTHONPATH.
    # Explicit parent entry lets the absolute script import rooms-first modules.
    (args.output / "python312._pth").write_bytes(b"python312.zip\n.\nsite-packages\n..\n")
    (args.output / "DEPENDENCIES.json").write_text(json.dumps([
        {"name": name, "version": version, "url": url, "sha256": hash_}
        for name, version, url, hash_ in ARTIFACTS], indent=2) + "\n", encoding="utf-8")
    if os.name == "nt":
        isolated = args.output.resolve()
        subprocess.run([str(isolated / "python.exe"), "-c",
                        "import numpy,scipy; from scipy import sparse,ndimage; from scipy.optimize import milp; assert numpy.__version__=='2.3.5' and scipy.__version__=='1.17.0'"],
                       cwd=isolated.parent, check=True, timeout=30, creationflags=0x08000000)
if __name__ == "__main__":
    main()
