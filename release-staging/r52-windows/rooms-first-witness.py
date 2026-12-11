#!/usr/bin/env python3
"""Compare stable generator output through the real sidecar on both release platforms."""
import argparse, hashlib, json, os, subprocess
from pathlib import Path

p = argparse.ArgumentParser(description=__doc__)
p.add_argument("interpreter", type=Path)
p.add_argument("sidecar", type=Path)
p.add_argument("output", type=Path)
a = p.parse_args()
cases = [
    {"version": 1, "seed": "4", "depth": 1},
    {"version": 1, "seed": "62", "depth": 20, "history": {}},
    {"version": 1, "seed": "62", "depth": 30, "history": {}},
    {"version": 1, "seed": "62", "depth": 40, "history": {}},
]
# A venv's python is commonly a symlink. Keep its path in argv so it
# finds that venv's pyvenv.cfg and version-pinned dependencies.
finished = subprocess.run([str(a.interpreter.absolute()), "-u", str(a.sidecar.resolve())],
                          cwd=a.sidecar.resolve().parent, text=True, capture_output=True,
                          input="".join(json.dumps(case)+"\n" for case in cases),
                          creationflags=0x08000000 if os.name == "nt" else 0, timeout=450)
if finished.returncode:
    raise RuntimeError(f"Generator exited {finished.returncode}: {finished.stderr.strip()}")
results = [json.loads(line) for line in finished.stdout.splitlines()]
if len(results) != len(cases):
    raise ValueError(f"Expected {len(cases)} witnesses, got {len(results)}")
def canonical(value):
    # Cross-platform libm differences below display/gameplay precision do not
    # excuse a single changed tile, terrain tag, horde body, item or stair.
    if isinstance(value, float):
        return round(value, 10)
    if isinstance(value, list):
        return [canonical(item) for item in value]
    if isinstance(value, dict):
        return {key: canonical(item) for key, item in value.items()}
    return value

witness = []
for case, response in zip(cases, results):
    if not response.get("ok") or response.get("depth") != case["depth"]:
        raise ValueError(f"Generator failed witness request: {case}: {response}")
    width, height = response["width"], response["height"]
    if width != 79 or height != 29 or len(response["tiles"]) != width * height:
        raise ValueError(f"Unexpected floor dimensions: {width} by {height}")
    payload = json.dumps(canonical(response), sort_keys=True, separators=(",", ":")).encode("utf-8")
    witness.append({"case": case, "sha256": hashlib.sha256(payload).hexdigest()})
a.output.write_bytes((json.dumps(witness, indent=2) + "\n").encode("utf-8"))
