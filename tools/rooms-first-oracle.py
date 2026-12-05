#!/usr/bin/env python3
"""Compare per-stage witnesses over complete, history-threaded Rooms First runs."""
import argparse
import gzip
import hashlib
import json
from pathlib import Path
import shlex
import subprocess
import time


def canonical(value):
    # libm differences below game/display precision are not an observable change.
    if isinstance(value, float):
        return round(value, 10)
    if isinstance(value, list):
        return [canonical(item) for item in value]
    if isinstance(value, dict):
        return {key: canonical(item) for key, item in value.items()}
    return value


def digest(value):
    payload = json.dumps(canonical(value), sort_keys=True, separators=(",", ":"),
                         ensure_ascii=True, allow_nan=False).encode()
    return hashlib.sha256(payload).hexdigest()


def walk(args):
    with subprocess.Popen(shlex.split(args.generator), stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, text=True, encoding="utf-8") as proc:
        try:
            for seed in args.seed:
                history = None
                for depth in range(1, args.depth + 1):
                    request = dict(version=1, seed=seed, depth=depth, history=history, extras=[])
                    start = time.perf_counter()
                    proc.stdin.write(json.dumps(request) + "\n")
                    proc.stdin.flush()
                    line = proc.stdout.readline()
                    if not line:
                        raise RuntimeError(f"Generator exited during seed {seed}, depth {depth}")
                    result = json.loads(line)
                    elapsed = round(1000 * (time.perf_counter() - start), 2)
                    if (not result.get("ok") or result.get("depth") != depth
                            or (result.get("width"), result.get("height")) != (79, 29)
                            or len(result.get("tiles", [])) != 79 * 29):
                        raise RuntimeError(f"Invalid floor from seed {seed}, depth {depth}: {result.get('error')}")
                    history = result["history"]
                    yield request, result, elapsed
        finally:
            proc.stdin.close()
        if proc.wait() != 0:
            raise RuntimeError("Generator exited unsuccessfully")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--generator", required=True, help="Command serving the version 1 JSONL protocol")
    parser.add_argument("--seed", action="append", required=True)
    parser.add_argument("--depth", type=int, choices=range(1, 41), default=40)
    parser.add_argument("--write", type=Path, help="Write compact witnesses (no timings)")
    parser.add_argument("--compare", type=Path, help="Compare against previously written witnesses")
    parser.add_argument("--payloads", type=Path, help="Write full floor plans as gzipped JSONL")
    args = parser.parse_args()
    witnesses = []
    failures = []
    expected = {}
    if args.compare:
        expected = {(row["seed"], row["depth"]):row["fields"]
                    for row in json.loads(args.compare.read_text())}
    payloads = gzip.open(args.payloads, "wt", encoding="utf-8") if args.payloads else None
    try:
        for request, result, elapsed in walk(args):
            seed, depth = request["seed"], request["depth"]
            fields = {key:digest(value) for key, value in sorted(result.items())}
            witnesses.append(dict(seed=seed, depth=depth, fields=fields))
            if payloads:
                payloads.write(json.dumps(dict(request=request, result=result), separators=(",", ":")) + "\n")
            if args.compare:
                prior = expected.pop((seed, depth), None)
                if prior != fields:
                    differs = (sorted(key for key in prior.keys() | fields.keys()
                                      if prior.get(key) != fields.get(key)) if prior else ["missing baseline"])
                    failures.append((seed, depth, differs))
            print(f"{seed} depth {depth:02}: {elapsed:7.2f} ms (retry {result.get('geometry_retry', '?')})", flush=True)
    finally:
        if payloads:
            payloads.close()
    if args.write:
        args.write.write_text(json.dumps(witnesses, indent=2) + "\n")
    for seed, depth, fields in failures:
        print(f"MISMATCH {seed} depth {depth}: {', '.join(fields)}")
    if expected:
        print(f"{len(expected)} reference floors were not exercised.")
    print(f"{len(witnesses)} generated; {len(failures)} mismatched; {len(expected)} untested reference floors.")
    return 1 if failures or expected else 0


if __name__ == "__main__":
    raise SystemExit(main())
