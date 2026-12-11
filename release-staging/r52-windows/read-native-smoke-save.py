#!/usr/bin/env python3
"""Attest to a new descent and to the last persisted turn in the real desktop save."""
import hashlib
import json
import re
import struct
import sys
import zlib
from pathlib import Path

magic = b"CCG-INCREMENTAL-SAVE/1\n"
frame = re.compile(rb"([CB]) ([0-9a-f]{16}) ([0-9a-f]{8}) ([0-9a-f]{8}) ([0-9a-f]{8}) ([0-9a-f]{8})\n")
path = Path(sys.argv[1])
raw = path.read_bytes()
if len(raw) > 32*1024*1024:
    raise ValueError("Unexpectedly large release smoke save")
batches = []
if raw.startswith(magic):
    cursor = raw.index(b"\n", len(magic))+1
    previous = zlib.crc32(raw[:cursor])
    checkpoint = None
    sequence = 0
    while cursor+55 <= len(raw):
        start = cursor
        match = frame.fullmatch(raw[start:start+55])
        if not match:
            raise ValueError("Unexpected incremental frame format")
        kind = match[1]
        seq, linked, length, crc, header_crc = (int(match[n],16) for n in range(2,7))
        if seq != sequence or linked != previous or header_crc != zlib.crc32(raw[start:start+45]):
            raise ValueError("Unexpected incremental frame checksum chain")
        payload = raw[start+55:start+55+length]
        cursor = start+55+length+14
        if cursor > len(raw):
            break  # writer hasn't finished appending another frame yet
        calculated = zlib.crc32(b"CCG-INCREMENTAL-FRAME/1\0" + kind + struct.pack(">QII",seq,linked,length)+payload)
        if crc!=calculated or raw[cursor-14:cursor]!=f"\nEND {crc:08x}\n".encode():
            raise ValueError("Unexpected incremental frame payload proof")
        decoded = json.loads(payload)
        if sequence == 0 and kind == b"C":
            checkpoint = decoded
        elif sequence > 0 and kind == b"B":
            batches.extend(decoded.get("operations", decoded.get("receipts", [])))
        else:
            raise ValueError("Unexpected checkpoint/batch kind")
        sequence += 1
        previous = calculated
    if checkpoint is None:
        raise ValueError("Incomplete incremental save checkpoint")
else:
    checkpoint = json.loads(raw)
r = checkpoint.get("run",checkpoint)
tick = r["tick"]
wait_receipts = 0
move_receipts = 0
for entry in batches:
    operation = entry.get("command")
    if operation:
        tick = struct.unpack(">d",entry["after"]["tick_bits"].to_bytes(8,"big"))[0]
        wait_receipts += operation.get("type") == "wait"
        move_receipts += operation.get("type") == "move"
depth1 = next((f for f in r["floors"] if f["depth"]==1), {})
print(json.dumps({
    "seed":r["seed"], "depth":r["depth"], "roomsFirstBirth":r.get("roomsFirstBirth"),
    "roomsFirstNativeBirth":r.get("roomsFirstNativeBirth"), "status":r["status"], "session":checkpoint.get("session","core-format"),
    "checkpoint_tick":r["tick"], "tick":tick, "wait_receipts":wait_receipts, "move_receipts":move_receipts,
    "roomsFirstFeatureDensityBirth":r.get("roomsFirstFeatureDensityBirth"),
    "floor1_nonvent_features":sum((depth1.get("roomsFirstHistory",{}).get("feature_counts") or {}).values()),
    "floor1_terrain_cells":len(depth1.get("roomsFirstTerrain",[])),
    "save_sha256":hashlib.sha256(raw).hexdigest(),
}))
