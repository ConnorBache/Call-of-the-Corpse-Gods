#!/usr/bin/env python3
"""Append tracked generator plus a validated private interpreter to the signed-off game payload."""
import argparse, hashlib, json, shutil, stat, subprocess, zipfile
from pathlib import Path

def info(name):
    item = zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
    item.create_system = 3
    item.compress_type = zipfile.ZIP_DEFLATED
    item.external_attr = (stat.S_IFREG | 0o644) << 16
    return item

def sha(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("base", type=Path)
    p.add_argument("checkout", type=Path)
    p.add_argument("python", type=Path)
    p.add_argument("output", type=Path)
    a = p.parse_args()
    expected = json.loads((a.python / "DEPENDENCIES.json").read_text(encoding="utf-8"))
    if not (a.python / "python.exe").is_file() or len(expected) != 3:
        raise ValueError("Missing pinned generator runtime")
    inventory = {}
    for path in sorted(a.python.rglob("*")):
        if path.is_file() and path.suffix != ".pyc" and "__pycache__" not in path.parts:
            relative = path.relative_to(a.python).as_posix()
            inventory[f"rooms-first/python/{relative}"] = path
    tracked = subprocess.check_output(["git", "-C", str(a.checkout), "ls-files", "-z", "--", "rooms-first/"])
    for name in tracked.decode("utf-8").strip("\0").split("\0"):
        path = a.checkout / name
        if not name.startswith("rooms-first/") or name.startswith("rooms-first/python/") or not path.is_file() or path.is_symlink():
            raise ValueError(f"Unexpected tracked generator file: {name!r}")
        inventory[name] = path
    if "rooms-first/game_bridge/generate.py" not in inventory:
        raise ValueError("Source commit lacks the tracked rooms-first bridge")
    with zipfile.ZipFile(a.base) as base, zipfile.ZipFile(a.output, "x", zipfile.ZIP_DEFLATED, compresslevel=6) as dst:
        manifest = json.loads(base.read("MANIFEST.json"))
        if set(base.namelist()) & set(inventory):
            raise ValueError("Base archive already contains an overlapping generator layout")
        for old in base.infolist():
            if old.filename in {"MANIFEST.json", "START-HERE.txt"}:
                continue
            with base.open(old) as source, dst.open(info(old.filename), "w", force_zip64=False) as out:
                shutil.copyfileobj(source, out)
        start = ("Extract the entire ZIP to a new folder. Open corpse-desktop.exe.\n"
                 "Keep SDL2.dll and the rooms-first folder next to the game. You do not need to install Python.\n"
                 "Existing saves should be kept; use Continue if you want to continue a run.\n").encode()
        dst.writestr(info("START-HERE.txt"), start)
        for name, path in sorted(inventory.items()):
            with path.open("rb") as source, dst.open(info(name), "w", force_zip64=False) as out:
                shutil.copyfileobj(source, out)
        manifest["files"] = [entry for entry in manifest["files"] if entry["path"] != "START-HERE.txt"]
        manifest["files"].append({"path": "START-HERE.txt", "bytes": len(start), "sha256": hashlib.sha256(start).hexdigest()})
        manifest["files"].extend({"path": name, "bytes": path.stat().st_size, "sha256": sha(path)} for name, path in inventory.items())
        manifest["files"].sort(key=lambda entry: entry["path"])
        manifest["rooms_first"] = {
            "launcher": "rooms-first/python/python.exe", "sidecar": "rooms-first/game_bridge/generate.py",
            "dependencies": expected, "environment": "isolated private CPython, no end-user Python or pip required",
        }
        dst.writestr(info("MANIFEST.json"), (json.dumps(manifest, indent=2) + "\n").encode())
    with zipfile.ZipFile(a.output) as final:
        if len(set(final.namelist())) != len(final.namelist()) or set(final.namelist()) != {m["path"] for m in manifest["files"]} | {"MANIFEST.json"}:
            raise ValueError("Final bundle manifest does not match ZIP directory")
        for entry in manifest["files"]:
            with final.open(entry["path"]) as file:
                if hashlib.file_digest(file, "sha256").hexdigest() != entry["sha256"]:
                    raise ValueError(f"Final archive hash mismatch: {entry['path']}")
    sha_file = a.output.with_name("SHA256SUMS.txt")
    sha_file.write_bytes(f"{sha(a.output)}  {a.output.name}\n".encode())
if __name__ == "__main__":
    main()
