#!/usr/bin/env python3
"""Build the offline HTML from the current native profile exporter."""
import argparse
import json
from pathlib import Path
import subprocess

p = argparse.ArgumentParser()
p.add_argument("--runtime", type=Path, required=True)
p.add_argument("--output", type=Path, required=True)
a = p.parse_args()
base = Path(__file__).resolve().parent
commit = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=base, text=True).strip()
profiles = json.loads(a.runtime.read_text(encoding="utf-8"))
assert len(profiles) >= 83 and len({m["id"] for m in profiles}) == len(profiles)
profiles.sort(key=lambda m: m["name"].casefold())
data = json.dumps({"source_commit": commit, "revision": 52, "profiles": profiles},
                  ensure_ascii=False, separators=(",", ":"), allow_nan=False).replace("<", "\\u003c")
a.output.write_text((base / "editor.html").read_text(encoding="utf-8").replace("__MONSTER_DATA__", data), encoding="utf-8")
