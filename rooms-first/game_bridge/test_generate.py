"""Smoke and contract tests for the same producer packaged with the native game."""
import json
import os
import subprocess
import sys
import unittest
from collections import Counter
from pathlib import Path

from generate import W, H, build_floor, generate
from horde_placement import species_blessings
from stairs_generation import RunFloorHistory


def history(point=(5, 10), sphinx=None):
    return {"next_up_anchor": list(point), "sphinx_first_depth": sphinx}


class BridgeTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.results = {}
        for seed, depth in (("62", 1), ("203", 10), ("62", 20), ("90", 30), ("77", 40)):
            request = dict(version=1, seed=seed, depth=depth)
            if depth > 1:
                request["history"] = history()
            cls.results[depth] = generate(request)

    def test_real_tiles_and_lots(self):
        for depth, floor in self.results.items():
            self.assertTrue(floor["ok"])
            self.assertEqual((floor["width"], floor["height"]), (W, H))
            for name in ("tiles", "ground", "materials", "biomes"):
                self.assertEqual(len(floor[name]), W * H)
            counts = Counter((obj["kind"], obj["id"]) for obj in floor["loot"])
            self.assertIn(counts["potion", "power"], (1, 2))
            self.assertIn(counts["potion", "magick"], (1, 2))
            self.assertEqual(sum(itm["kind"] == "amulet" for itm in floor["loot"]), int(depth <= 10))
            for name, entry in (("up", floor["up"]), ("down", floor["down"])):
                if entry is not None:
                    x, y = entry["middle"]
                    self.assertEqual(floor["tiles"][y*W+x], name)
            if floor["down"] is not None:
                self.assertNotEqual(floor["up"]["part"], floor["down"]["part"])
                self.assertEqual(floor["history"]["next_up_anchor"], floor["down"]["middle"])
            self.assertEqual(len({tuple(itm["at"]) for itm in floor["loot"]}), len(floor["loot"]))

    def test_budget_data_matches_spawned_entities(self):
        by_species = species_blessings()
        for depth, floor in self.results.items():
            ordinary = [m for m in floor["mobs"] if not m["scripted"] or m["species"] == "dragon" and depth == 40]
            self.assertEqual(sum(by_species[m["species"]] for m in ordinary), floor["horde"]["blessings"])
            if depth != 40:
                self.assertEqual(len({m["pack_instance"] for m in ordinary}), floor["horde"]["count"])
            else:
                self.assertEqual(Counter(m["species"] for m in ordinary), {"dragon": 5})
            occupied = [tuple(a["at"]) for a in floor["mobs"] + floor["loot"]]
            self.assertEqual(len(occupied), len(set(occupied)))

    def test_objective_coordinates_reachable_and_terminal(self):
        for depth, kind in ((20, "flesh-administrator"), (30, "pearl-of-the-flesh"),
                            (40, "portal-to-apollyon")):
            floor = self.results[depth]
            obj = floor["objective"]
            self.assertEqual(obj["kind"], kind)
            self.assertEqual(floor["partitions"][obj["part"]], "apollyonic")
            x, y = obj["at"]
            self.assertEqual(floor["tiles"][y*W+x], "otherworldly stone")
            if depth == 20:
                self.assertTrue(any(m["species"] == kind and m["at"] == obj["at"] for m in floor["mobs"]))
            elif depth == 30:
                a, b = obj["effigy"]
                self.assertEqual(abs(x-a)+abs(y-b), 1)
            else:
                self.assertIsNone(floor["down"])
                self.assertEqual(set(floor["partitions"]), {"apollyonic"})

    def test_link_endpoints_and_direction(self):
        hazard_types = set()
        for floor in self.results.values():
            def tile(p):
                x, y = p
                return floor["tiles"][y*W+x]
            for link in floor["portals"]:
                self.assertEqual(tile(link["at"]), "portal")
                self.assertEqual(tile(link["to"]), "portal")
            for link in floor["wrongspace"]:
                self.assertEqual(tile(link["at"]), link["kind"])
                if link["to"] is not None:
                    self.assertEqual(tile(link["to"]), link["kind"])
            for vector in floor["currents"]:
                self.assertEqual(tile(vector["at"]), "deep water")
                self.assertEqual(max(map(abs, vector["direction"])), 1)
            for vent in floor["vents"]:
                self.assertEqual(tile(vent["at"]), vent["kind"])
                self.assertIn(vent["period"], range(10, 31))
                self.assertIn(vent["first_pulse"], range(1, vent["period"] + 1))
            hazard_types.update(floor["tiles"])
        self.assertGreater(len(hazard_types & {"brimstone", "lava", "acid", "wrongspace", "deep water", "chasm"}), 1)

    def test_repeatable_cli_and_native_extras(self):
        extras = [dict(kind="ammo", id="arrows", tier=5), dict(kind="weapon", id="composite-bow", tier=1)]
        request = dict(version=1, depth=2, seed="62", history=self.results[1]["history"], extras=extras)
        args = [sys.executable, "-u", str(Path(__file__).with_name("generate.py"))]
        def output(hash_seed):
            return subprocess.run(args, input=json.dumps(request).encode()+b"\n",
                                  check=True, capture_output=True,
                                  env=dict(os.environ, PYTHONHASHSEED=hash_seed)).stdout
        a = output("15")
        self.assertEqual(a, output("79"))
        parsed = json.loads(a)
        self.assertEqual([{k: item[k] for k in ("kind", "id", "tier")}
                          for item in parsed["loot"] if item["kind"] in ("weapon", "ammo")], extras)

    def test_history_reconstruction(self):
        _, next_history = build_floor("bridge-history", 1, RunFloorHistory())
        explicit, _ = build_floor("bridge-history", 2, next_history)
        implicit = generate(dict(version=1, depth=2, seed="bridge-history"))
        self.assertEqual(explicit, implicit)


if __name__ == "__main__":
    unittest.main()
