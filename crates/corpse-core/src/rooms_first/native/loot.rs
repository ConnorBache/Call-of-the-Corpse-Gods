//! Native Rooms First loot slate and location lottery.
use super::{geometry::{H, W}, rng::Random};

const POTIONS: [&str; 16] = ["Healing", "Energy", "Incineration", "Caustic Gas", "Paralysis", "Telepathy",
    "Levitation", "Speed", "Invisibility", "Descent", "Fire Immunity", "Darkness",
    "Teleportation", "Shattering", "Confusing", "Floods"];
const AMULETS: [&str; 10] = ["Iceblast", "Lightning", "Firebolt", "Poison", "Blinking", "Vanish",
    "Roots", "Wall", "Discord", "Beckoning"];
pub(super) fn amulet_id(effect:&str)->String{
    match effect{"Blinking"=>"blinking".into(),"Vanish"=>"teleportation".into(),
        "Wall"=>"obstruction".into(),_=>effect.to_lowercase()}
}
pub(super) fn coven_amulet(seed:u64,depth:u32,(x,y):(i16,i16))->String {
    let mut rng=Random::from_str(&format!("{seed}:{depth}:{x}:{y}:coven-amulet"));
    amulet_id(AMULETS[rng.below(AMULETS.len())])
}
pub(super) const STATS: [&str; 6] = ["Damage", "Accuracy", "Dodge", "Max HP", "Damage Reduction", "Max Energy"];

pub(super) fn stat_ring_tier(depth: u32, rng: &mut Random) -> u32 {
    let band = (depth - 1) / 5 + 1;
    let mut roll = rng.below(16);
    if band == 1 {
        return match roll { 0..=5 => 1, 6..=11 => 2, 12..=13 => 3, _ => 4 };
    }
    for (i, mass) in [1, 4, 6, 4, 1].into_iter().enumerate() {
        if roll < mass { return 2 * band - 2 + i as u32; }
        roll -= mass;
    }
    unreachable!("sixteen-way roll always matches a tier")
}

// Replay the block's 1d3, then (only on a miss) 1d2 from a separate
// seed. No dependency on which floors were generated or previously visited.
fn magick_on(seed: &str, depth: u32) -> bool {
    let block = (depth - 1) / 3;
    let mut rng = Random::from_str(&format!("{seed}:{block}:magick-potion"));
    let chosen = if rng.below(3) == 0 { 0 } else if rng.below(2) == 0 { 1 } else { 2 };
    depth == block * 3 + 1 + chosen
}

pub(super) fn deck(seed: &str, depth: u32, loot_pacing: bool) -> Vec<String> {
    let mut rng = Random::from_str(&format!("{seed}:{depth}:loot-deck"));
    let mut items = vec!["Potion of Power".to_string(); 1 + rng.below(2)];
    let legacy_count = 1 + rng.below(2); // Keep the other loot rolls stable.
    let count = if loot_pacing { usize::from(magick_on(seed, depth)) } else { legacy_count };
    items.extend(std::iter::repeat_n("Potion of Magick".to_string(), count));
    if depth <= 10 { items.push(format!("{} Amulet", AMULETS[rng.below(AMULETS.len())])); }
    let band = (depth - 1) / 5;
    let mut ring_rng = Random::from_str(&format!("{seed}:{band}:guaranteed-stat-ring"));
    if depth == 5 * band + 1 + ring_rng.below(2) as u32 {
        let tier = stat_ring_tier(depth, &mut rng);
        items.push(format!("{} Ring · tier {tier}", STATS[rng.below(STATS.len())]));
    }
    for _ in 0..1 + rng.below(2) {
        items.push(format!("Potion of {}", POTIONS[rng.below(POTIONS.len())]));
    }
    rng.shuffle(&mut items);
    items
}

const N: usize = W as usize * H as usize;
const DIRS: [(i16, i16); 8] = [(0,-1),(1,0),(0,1),(-1,0),(1,-1),(1,1),(-1,1),(-1,-1)];
// A 79x29 map has fewer than 192 disjoint 4x4 rooms, even before grace areas.
type Rooms = [u64; 3];
const EMPTY: Rooms = [0; 3];

#[derive(Clone, Copy, Default)]
pub(super) struct Cell {
    pub tile: Tile,
    pub door: bool,
    pub occupied: bool,
    pub hallway: bool,
    pub cool_room: Option<usize>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Tile { #[default] Solid, Ground, Hazard, Other }
impl Tile {
    pub(super) fn from_material(tile: &str) -> Self {
        match tile {
            "wall" | "tree" | "grate" | "wall vent" => Self::Solid,
            "chasm" | "lava" | "hellfire" | "acid" | "hellfire river" | "acid river" | "mouth" => Self::Hazard,
            "chiseled stone" | "rocky earth" | "flesh" | "grass" | "sand" | "uneven stone"
            | "honeycomb" | "Extradimensional Space" | "snow" | "contorted flesh" | "stomach lining"
            | "tongue" | "otherworldly stone" | "shallow water" | "honey" | "floor" | "gums" | "pollen flowers" | "trap door" | "cleansing dark vent" | "cleansing fire vent" => Self::Ground,
            "cleansing brazier" => Self::Hazard,
            _ => Self::Other,
        }
    }
    fn passable(self) -> bool { !matches!(self, Self::Solid | Self::Hazard) }
}

pub(super) struct Graph {
    pub(super) edges: Vec<Vec<usize>>,
    doors: Vec<bool>,
    cool: Vec<Rooms>,
    pub(super) eligible: Vec<usize>,
    pub up: usize,
}
impl Graph {
    /// O(V+E) time and space; diagonal walking cannot clip solid corners.
    pub(super) fn new(cells: &[Cell], up: usize, up_approach: usize) -> Self {
        assert_eq!(cells.len(), N);
        let mut edges = vec![vec![]; N];
        let mut eligible = Vec::new();
        let mut cool = vec![EMPTY; N];
        let index = |x, y| (y * W + x) as usize;
        for (i, cell) in cells.iter().enumerate() {
            let (x, y) = (i as i16 % W, i as i16 / W);
            if cell.tile.passable() {
                for (dx, dy) in DIRS {
                    let (a, b) = (x + dx, y + dy);
                    if !(0..W).contains(&a) || !(0..H).contains(&b) { continue; }
                    let j = index(a, b);
                    if !cells[j].tile.passable() { continue; }
                    if dx != 0 && dy != 0 && (cells[index(a, y)].tile == Tile::Solid
                        || cells[index(x, b)].tile == Tile::Solid) { continue; }
                    edges[i].push(j);
                }
            }
            if let Some(room) = cell.cool_room { cool[i][room / 64] = 1 << (room % 64); }
            if cell.tile == Tile::Ground && !cell.door && !cell.occupied && !cell.hallway {
                eligible.push(i);
            }
        }
        cool[up] = cool[up_approach];
        Self { edges, doors: cells.iter().map(|c| c.door).collect(), cool, eligible, up }
    }
    /// O(V+E) time via BFS; tie order must match the shipped planner because
    /// equally short paths need not have the same door/cool-room weights.
    pub(super) fn search(&self, source: usize) -> Vec<Option<Route>> {
        let mut paths = vec![None; self.edges.len()];
        paths[source] = Some(Route::default());
        let mut queue = vec![source];
        let mut head = 0;
        while let Some(&i) = queue.get(head) {
            head += 1;
            let prior = paths[i].unwrap();
            for &j in &self.edges[i] {
                if paths[j].is_some() { continue; }
                let passed = std::array::from_fn(|k| prior.passed[k] | self.cool[j][k]);
                paths[j] = Some(Route { steps: prior.steps + 1,
                    doors: prior.doors + u32::from(self.doors[j]), passed });
                queue.push(j);
            }
        }
        paths
    }
    /// O(I*(V+E)) time and O(V+E+I) total space; earlier source weights persist.
    pub(super) fn place(&self, seed: &str, items: Vec<String>) -> Result<Vec<Draw>, &'static str> {
        let mut rng = Random::from_str(seed);
        let mut weights = vec![0usize; self.edges.len()];
        let mut source = self.up;
        let first = self.search(source);
        let mut pool: Vec<_> = self.eligible.iter().copied()
            .filter(|&i| first[i].is_some_and(|r| r.steps > 0)).collect();
        if items.len() > pool.len() { return Err("not enough reachable safe item tiles"); }
        let mut output = Vec::with_capacity(items.len());
        for (n, name) in items.into_iter().enumerate() {
            let next;
            let paths = if n == 0 { &first } else { next = self.search(source); &next };
            let mut sum = 0;
            let cumulative: Vec<_> = pool.iter().map(|&i| {
                if let Some(path) = paths[i] {
                    let cool = path.cool(self.cool[source], self.cool[i]);
                    weights[i] += (path.steps + 20 * path.doors + 40 * cool) as usize;
                }
                sum += weights[i];
                sum
            }).collect();
            if sum == 0 { return Err("loot lottery has no positive weight"); }
            let roll = rng.below(sum);
            let index = pool.remove(cumulative.partition_point(|&value| value <= roll));
            let path = paths[index].ok_or("loot route became unreachable")?;
            output.push(Draw { name, index, source, weight: weights[index], total: sum, roll,
                steps: path.steps, doors: path.doors, cool_rooms: path.cool(self.cool[source], self.cool[index]) });
            source = index;
        }
        Ok(output)
    }
}
#[derive(Clone, Copy, Default)]
pub(super) struct Route { pub(super) steps: u32, doors: u32, passed: Rooms }
impl Route {
    fn cool(self, source: Rooms, target: Rooms) -> u32 {
        (0..self.passed.len()).map(|k| (self.passed[k] & !(source[k] | target[k])).count_ones()).sum()
    }
}
#[derive(Debug)]
pub(super) struct Draw {
    pub name: String, pub index: usize, pub source: usize, pub weight: usize, pub total: usize,
    pub roll: usize, pub steps: u32, pub doors: u32, pub cool_rooms: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct Witness {
        seed: String, depth: u32, tiles: String, up: usize, approach: usize,
        doors: Vec<usize>, occupied: Vec<usize>, halls: Vec<usize>, cool: Vec<(usize, usize)>,
        draws: Vec<Expected>,
    }
    #[derive(Deserialize)]
    struct Expected {
        name: String, #[serde(rename="where")] at: (usize,usize), from_where: (usize,usize),
        weight: usize, total: usize, roll: usize, steps: u32, doors: u32, cool_rooms: u32,
    }
    #[test]
    fn native_loot_matches_shipped_slates_routes_and_draws() {
        let tests: Vec<Witness> = serde_json::from_str(include_str!("loot_witness.json")).unwrap();
        assert_eq!(tests.len(), 6);
        let mut cooling_routes=0;
        let mut door_routes=0;
        for w in tests {
            let mut cells: Vec<_> = w.tiles.bytes().map(|b| Cell {
                tile: match b { b'X' => Tile::Solid, b'Y' => Tile::Hazard,
                    b'G' => Tile::Ground, _ => Tile::Other },
                ..Default::default()
            }).collect();
            for i in w.doors { cells[i].door=true; }
            for i in w.occupied { cells[i].occupied=true; }
            for i in w.halls { cells[i].hallway=true; }
            for (i,room) in w.cool { cells[i].cool_room=Some(room); }
            let graph=Graph::new(&cells,w.up,w.approach);
            let mut slate=deck(&w.seed,w.depth,false);
            slate.extend(["@native:0".to_owned(),"@native:1".to_owned()]);
            let draws=graph.place(&w.seed,slate).unwrap();
            assert_eq!(draws.len(),w.draws.len());
            let index=|(x,y)| y*W as usize+x;
            for (actual,want) in draws.iter().zip(&w.draws) {
                assert_eq!((&actual.name,actual.index,actual.source),(&want.name,index(want.at),index(want.from_where)),"{}:{}",w.seed,w.depth);
                assert_eq!((actual.weight,actual.total,actual.roll,actual.steps,actual.doors,actual.cool_rooms),
                    (want.weight,want.total,want.roll,want.steps,want.doors,want.cool_rooms));
                cooling_routes+=usize::from(actual.cool_rooms>0);
                door_routes+=usize::from(actual.doors>0);
                let cell=cells[actual.index];
                assert!(cell.tile==Tile::Ground && !cell.door && !cell.occupied && !cell.hallway);
            }
        }
        assert!(cooling_routes>0 && door_routes>0);
        assert_eq!(Tile::from_material("shallow water"),Tile::Ground);
        assert_eq!(Tile::from_material("deep water"),Tile::Other);
        assert_eq!(Tile::from_material("lava"),Tile::Hazard);
    }
}

#[test]
fn magick_pacing_guarantees_one_per_complete_trio() {
    let mut bins = [0; 3];
    for n in 0..300 {
        let seed = format!("magick-pacing-{n}");
        for start in (1..=37).step_by(3) {
            let mut total = 0;
            for depth in (start..=start+2).rev() {
                let slate = deck(&seed, depth, true);
                let legacy = deck(&seed, depth, false);
                let other = |mut rows: Vec<String>| {
                    rows.retain(|item| item != "Potion of Magick");
                    rows.sort();
                    rows
                };
                let count = slate.iter().filter(|name| *name == "Potion of Magick").count();
                assert_eq!(other(slate), other(legacy));
                total += count;
                bins[(depth-start) as usize] += count;
            }
            assert_eq!(total, 1, "seed {seed} floors {start}–{}", start+2);
        }
    }
    assert!(bins.iter().all(|&n| n > 1170 && n < 1430), "{bins:?}");
}
