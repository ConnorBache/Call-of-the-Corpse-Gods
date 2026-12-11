//! Bounded, reversible acid for lever-operated cleansing rooms.
//!
//! The source is an authored acid tile. A room owns only the additional cells
//! it painted, and saves each underlying tile so other liquid and land survive
//! a drain. No mutations of the authored terrain or global world RNG.
use crate::{Floor, Run};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct State {
    #[serde(default)]
    covered: BTreeMap<usize, String>,
    #[serde(default)]
    dry_frontier: BTreeSet<usize>,
    #[serde(default)]
    was_active: bool,
}

fn capacity(area: usize, n: usize) -> usize {
    // The permanent source counts toward the budget. Round 1.5 rooms up.
    area.saturating_add(area.div_ceil(2)).min(n).saturating_sub(1)
}

fn replaceable(tile: &str) -> bool {
    matches!(tile, "floor" | "grass" | "water" | "shallow-water" | "brush")
}

impl State {
    pub(crate) fn drying(&self) -> bool { !self.covered.is_empty() }

    pub(crate) fn validate(&self, f: &Floor, source: usize, area: usize) -> bool {
        let n = f.tiles.len();
        let cap = capacity(area, n);
        self.covered.len() <= cap && self.dry_frontier.len() <= cap
            && self.covered.iter().all(|(&p, t)| p < n && p != source && replaceable(t))
            && self.dry_frontier.iter().all(|p| *p < n && *p != source && !self.covered.contains_key(p))
    }
}

fn around(at: usize, row: usize, n: usize) -> impl Iterator<Item = usize> {
    let x = at % row;
    [
        at.checked_sub(row),
        (x > 0).then(|| at - 1),
        (x + 1 < row && at + 1 < n).then(|| at + 1),
        (at + row < n).then(|| at + row),
    ].into_iter().flatten()
}

// Like ichor, acid seeps through doors (including closed ones) but retains
// each door tile and its open/close rules. Fixtures aren't replaced, and
// temporary terrain is left to its owner.
struct Map<'a> {
    floor: &'a Floor,
    temporary: BTreeSet<usize>,
    doors: BTreeSet<usize>,
    grates: BTreeSet<usize>,
}
impl<'a> Map<'a> {
    fn new(floor: &'a Floor) -> Self {
        let temporary: BTreeSet<usize> = floor.revision50_temporary_terrain.as_ref().into_iter().flatten()
            .map(|t| t.cell).chain(floor.altered_chasms.as_ref().into_iter().flatten()
                .filter_map(|(at, _)| at.parse::<usize>().ok())).collect();
        let doors: BTreeSet<_> = floor.doors.as_ref().into_iter().flatten()
            .filter_map(|(at, _)| at.parse::<usize>().ok()).collect();
        let grates = floor.grates.as_ref().into_iter().flatten().map(|&at| at as usize).collect();
        Self { floor, temporary, doors, grates }
    }

    fn can_paint(&self, at: usize) -> bool {
        let f = self.floor;
        replaceable(&f.tiles[at])
            && !self.temporary.contains(&at) && !self.doors.contains(&at) && !self.grates.contains(&at)
            && !f.ice.as_ref().is_some_and(|tiles| tiles.get(at) == Some(&true))
            && !f.puddles.as_ref().is_some_and(|tiles| tiles.get(at) == Some(&true))
            && !f.hellfire.as_ref().is_some_and(|tiles| tiles.get(at) == Some(&true))
            && !f.vents.as_ref().is_some_and(|vents| vents.iter()
                .any(|v| v.at == at as f64))
            && !f.rooms_first_terrain.as_ref().and_then(|tiles| tiles.get(at)).is_some_and(|t|
                matches!(t.as_str(), "portal" | "trap door" | "incineration trap" | "everdark trap" |
                    "death gas trap" | "ground arms" | "tongue slide" | "gums" | "shifting pit" |
                    "ground vent" | "wall vent" | "everdark vent")
                || t.starts_with("cleansing "))
    }

    fn neighbors(&self, at: usize) -> impl Iterator<Item = usize> + '_ {
        let (w, n) = (self.floor.width(), self.floor.tiles.len());
        around(at, w, n).flat_map(move |p| {
            let through = self.doors.contains(&p) && !self.temporary.contains(&p)
                && matches!(self.floor.tiles[p].as_str(), "floor" | "grass");
            if through {
                let opposite = if p > at { p.checked_add(p - at) } else { p.checked_sub(at - p) };
                let destination = opposite.filter(|&q| around(p, w, n).any(|other| q == other));
                [Some(p), destination].into_iter().flatten()
            } else {
                [Some(p), None].into_iter().flatten()
            }
        })
    }
}

fn spread(f: &mut Floor, source: usize, area: usize, state: &mut State) -> bool {
    if f.tiles[source] != "acid" { return false; }
    let left = capacity(area, f.tiles.len()).saturating_sub(state.covered.len());
    if left == 0 { return false; }
    let map = Map::new(f);
    let next: BTreeSet<_> = std::iter::once(source).chain(state.covered.keys().copied())
        .filter(|&p| f.tiles[p] == "acid")
        .flat_map(|p| map.neighbors(p))
        .filter(|&p| map.can_paint(p) && !state.covered.contains_key(&p))
        .collect();
    let dirty = !next.is_empty();
    for p in next.into_iter().take(left) {
        state.covered.insert(p, std::mem::replace(&mut f.tiles[p], "acid".into()));
    }
    dirty
}

fn can_dry(f: &Floor, p: usize) -> bool {
    f.tiles[p] == "acid" || f.revision50_temporary_terrain.as_ref().is_some_and(|tiles|
        tiles.iter().any(|t| t.cell == p && t.previous == "acid" && t.tile == f.tiles[p]))
        || f.altered_chasms.as_ref().is_some_and(|tiles|
            tiles.get(&p.to_string()).is_some_and(|t| t.tile == "acid" && f.tiles[p] == "chasm"))
}

fn dry(f: &mut Floor, p: usize, previous: String) {
    if f.tiles[p] == "acid" {
        f.tiles[p] = previous;
    } else if let Some(t) = f.revision50_temporary_terrain.as_mut().and_then(|tiles|
        tiles.iter_mut().find(|t| t.cell == p && t.previous == "acid" && t.tile == f.tiles[p]))
    {
        t.previous = previous;
    } else if let Some(t) = f.altered_chasms.as_mut().and_then(|tiles| tiles.get_mut(&p.to_string())) {
        t.tile = previous;
    }
}

fn hash(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}

fn drain(f: &mut Floor, state: &mut State, salt: u64) -> bool {
    let map = Map::new(f);
    let mut next: BTreeSet<_> = if state.was_active { BTreeSet::new() } else {
        state.dry_frontier.iter().flat_map(|&p| map.neighbors(p))
            .filter(|p| state.covered.contains_key(p) && can_dry(f, *p))
            .collect()
    };
    if next.is_empty() {
        // Scatter deterministic random dry spots at shutoff. If an unrelated
        // terrain edit disconnected a remaining pocket, seed that pocket too.
        let mut candidates: Vec<_> = state.covered.keys().copied().filter(|&p| can_dry(f, p)).collect();
        candidates.sort_unstable_by_key(|&p| (hash(salt ^ p as u64), p));
        let seeds = candidates.len().div_ceil(8);
        next.extend(candidates.into_iter().take(seeds));
    }
    for &p in &next {
        dry(f, p, state.covered.remove(&p).unwrap());
    }
    let dirty = !next.is_empty();
    if state.covered.is_empty() { next.clear(); }
    state.dry_frontier = next;
    dirty
}

fn step(f: &mut Floor, source: usize, area: usize, active: bool, state: &mut State, salt: u64) {
    // Forget acid destroyed by permanent alterations. A shifting pit keeps its
    // temporarily covered acid, so we revisit it after it uncovers the tile.
    state.covered.retain(|&p, _| can_dry(f, p) || crate::shifting_pit::covering(f, p).is_some());
    let changed = if active {
        state.dry_frontier.clear();
        spread(f, source, area, state)
    } else {
        drain(f, state, salt)
    };
    state.was_active = active;
    f.dirty |= changed;
}

/// Only awake/drying acid rooms do work. O(C log C + D + T + G) memory/time
/// apart from per-candidate fixture scans, with C limited to 1.5 room areas;
/// D/T/G are door, transient terrain and grate counts on the current floor.
pub(crate) fn tick(r: &mut Run) -> Result<(), String> {
    if crate::dreamwalking::context_dream(r) { return Ok(()); }
    use crate::cleansing_rooms::Kind;
    let Some(f) = r.floor() else { return Ok(()); };
    if f.width() == 0 || !f.rooms_first_cleansing_rooms.as_ref().is_some_and(|rooms|
        rooms.values().any(|room| room.kind == Kind::Acid && (room.active || !room.acid.covered.is_empty()
            || room.acid.was_active)))
    {
        return Ok(());
    }
    let salt = (crate::rng::seed_hash(&r.seed) as u64) << 32 ^ r.depth.to_bits() ^ (r.tick as u64);
    let f = r.floor_mut().unwrap();
    let mut rooms = std::mem::take(f.rooms_first_cleansing_rooms.as_mut().unwrap());
    for room in rooms.values_mut().filter(|room| room.kind == Kind::Acid) {
        if room.source < f.tiles.len() && (room.active || !room.acid.covered.is_empty() || room.acid.was_active) {
            step(f, room.source, room.area, room.active, &mut room.acid, salt ^ (room.source as u64));
        }
    }
    f.rooms_first_cleansing_rooms = rooms.into();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Floor {
        let mut tiles=vec!["wall".into();81];
        for y in 1..8 { for x in 1..8 { tiles[y*9+x]="floor".into(); } }
        tiles[10]="acid".into();
        tiles[12]="grass".into();
        tiles[13]="shallow-water".into();
        tiles[14]="acid".into(); // unrelated acid can never be drained
        Floor {width:9.0.into(),height:9.0.into(),tiles,..Default::default()}
    }

    #[test]
    fn cleansing_acid_spreads_one_layer_caps_and_restores_through_save() {
        let mut f=fixture();
        let original=f.tiles.clone();
        let mut state=State::default();
        step(&mut f,10,16,true,&mut state,5);
        assert_eq!(state.covered.len(),2);
        assert!(!state.covered.contains_key(&12));
        for _ in 0..24 { step(&mut f,10,16,true,&mut state,5); }
        assert_eq!(state.covered.len(),23);
        assert_eq!(f.tiles[12],"acid");
        assert_eq!(f.tiles[13],"acid");
        assert!(state.validate(&f,10,16));

        let mut from_save:State=serde_json::from_str(&serde_json::to_string(&state).unwrap()).unwrap();
        let mut same=f.clone();
        step(&mut f,10,16,false,&mut state,5);
        step(&mut same,10,16,false,&mut from_save,5);
        assert_eq!(state,from_save);
        assert_eq!(f.tiles,same.tiles);
        assert_eq!(state.covered.len(),20);
        for i in 0..24 { step(&mut f,10,16,false,&mut state,6+i); }
        assert_eq!(f.tiles,original);
        assert_eq!(state,State::default());
    }

    #[test]
    fn cleansing_acid_seeps_past_doors_and_preserves_temporary_cover() {
        let mut f=fixture();
        // A closed doorway in a solid divider conducts acid, without being repainted.
        for y in 1..8 { f.tiles[y*9+3]="wall".into(); }
        let door=12;
        f.tiles[door]="floor".into();
        f.doors.get_or_insert_with(Default::default)
            .insert(door.to_string(),crate::FloorDoorsEntry{open:false,..Default::default()});
        let mut state=State::default();
        for _ in 0..12 { step(&mut f,10,30,true,&mut state,42); }
        assert_eq!(f.tiles[door],"floor");
        assert!(!f.doors.as_ref().unwrap()[&door.to_string()].open);
        assert_eq!(f.tiles[13],"acid");

        f.tiles[13]="shallow-water".into();
        f.revision50_temporary_terrain.get_or_insert_with(Vec::new).push(
            crate::revision50_control_amulets::TemporaryTerrain{cell:13,previous:"acid".into(),
                tile:"shallow-water".into(),expires_at:200.,covered_ichor:None});
        for _ in 0..32 { step(&mut f,10,30,false,&mut state,42); }
        assert_eq!(f.tiles[13],"shallow-water");
        assert_eq!(f.revision50_temporary_terrain.as_ref().unwrap()[0].previous,"shallow-water");
        assert_eq!(f.tiles[10],"acid");
        assert_eq!(f.tiles[14],"acid");
    }
}
