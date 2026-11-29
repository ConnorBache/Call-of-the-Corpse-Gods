//! Persistent, deterministic landmarks on the waking Apollyon route.
use crate::{Floor, Run};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const PORTAL_TITLE: &str = "Portal to Apollyon";
pub const PORTAL_DESCRIPTION: &str = "A portal to the realm of the gods, Apollyon.";
pub const ALTAR_TITLE: &str = "Altar of the Flesh";
pub const EFFIGY_TITLE: &str = "Effigy of the Flesh";

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Landmark {
    Pearl { altar: usize, effigy: usize },
    Portal { at: usize },
}

pub fn pearl_altar(f: &Floor) -> Option<usize> {
    match f.apollyon_landmark.as_ref()? { Landmark::Pearl { altar, .. } => Some(*altar), _ => None }
}
pub fn pearl_effigy(f: &Floor) -> Option<usize> {
    match f.apollyon_landmark.as_ref()? { Landmark::Pearl { effigy, .. } => Some(*effigy), _ => None }
}
pub fn portal_cell(f: &Floor) -> Option<usize> {
    match f.apollyon_landmark.as_ref()? { Landmark::Portal { at } => Some(*at), _ => None }
}
pub fn portal_at(f: &Floor, at: usize) -> bool { portal_cell(f) == Some(at) }

pub fn reserved_cell(f: &Floor, at: usize) -> bool {
    pearl_altar(f) == Some(at) || pearl_effigy(f) == Some(at) || portal_at(f, at)
}

/// O(map area) traversal and selection at generation only. Landmarks occupy
/// ordinary floor or grass, keep the stairs intact, and add no transition
/// geometry to the underlying pathfinding graph. The return value is where
/// startup should place the single Pearl item, if any.
pub fn place(r: &Run, f: &mut Floor, occupied: &HashSet<usize>) -> Result<Option<(f64, f64)>, String> {
    if !crate::apollyon::current(r) { return Ok(None); }
    let depth = crate::fast_mode::display_depth(r, f.depth);
    if depth != 30. && depth != 40. { return Ok(None); }
    if !f.apollyon_landmark.is_missing() { return Err("Apollyon landmark was already placed".into()); }
    let w = f.width();
    let h = f.height();
    if w == 0 || h == 0 { return Err("Invalid Apollyon floor geometry".into()); }
    let up = f.tiles.iter().position(|t| t == "up").ok_or("Apollyon floor has no up stairs")?;
    let mut reserved: HashSet<_> = crate::spawn_heatmap::fixture_cells(f).into_iter().collect();
    reserved.extend(crate::pocket_biomes::reserved(f));
    reserved.extend(crate::generation::fire_cells(f));
    reserved.extend(f.portals.as_ref().into_iter().flatten().flat_map(|p| [p.a,p.b]));
    for pocket in f.non_euclidean.as_ref().into_iter().flatten()
        .chain(f.speed_up.as_ref().into_iter().flatten())
    {
        reserved.extend(pocket.cells.iter().copied());
        for group in &pocket.groups {
            reserved.extend(group.sources.iter().copied());
            reserved.insert(group.destination);
        }
    }
    let reachable = crate::generation::reachable_without_braziers(f, None);
    let clear = |at: usize| {
        if w == 0 || at >= f.tiles.len() { return false; }
        let x = at % w; let y = at / w;
        x > 0 && x + 1 < w && y > 0 && y + 1 < h && reachable.contains(&at)
            && matches!(f.tiles[at].as_str(), "floor" | "grass")
            && !occupied.contains(&at) && !reserved.contains(&at)
            && !f.hellfire.as_ref().is_some_and(|v| v.get(at) == Some(&true))
            && !f.environment.as_ref().is_some_and(|v| v.fire.get(at).is_some_and(|n| *n > 0.))
    };
    let score = |at: usize| {
        let x = (at % w).abs_diff(up % w);
        let y = (at / w).abs_diff(up / w);
        (x*x+y*y,std::cmp::Reverse(at))
    };
    if depth == 40. {
        let at = (0..f.tiles.len()).filter(|&at| clear(at)).max_by_key(|&at| score(at))
            .ok_or("No safe reachable cell for the Portal to Apollyon")?;
        f.apollyon_landmark = Landmark::Portal { at }.into();
        return Ok(None);
    }
    // Prefer a conventional south-facing placement: the altar is in front
    // of the effigy with one clear approach, even in narrow rooms.
    let pair = (0..f.tiles.len()).filter(|&at| clear(at))
        .filter_map(|altar| {
            let effigy = altar - w;
            let front = altar + w;
            (clear(effigy) && clear(front)).then_some((altar, effigy))
        })
        .max_by_key(|&(altar,_)| score(altar))
        .or_else(|| (0..f.tiles.len()).filter(|&at| clear(at)).filter_map(|altar| {
            [(altar+1,altar-1),(altar-1,altar+1),(altar+w,altar-w)]
                .into_iter().find(|&(effigy,front)|clear(effigy)&&clear(front))
                .map(|(effigy,_)|(altar,effigy))
        }).max_by_key(|&(altar,_)| score(altar)))
        .ok_or("No safe reachable pair for the Pearl altar and effigy")?;
    let (altar, effigy) = pair;
    f.apollyon_landmark = Landmark::Pearl { altar, effigy }.into();
    Ok(Some(((altar % w) as f64, (altar / w) as f64)))
}

/// Reject malformed save/replay landmark values without rejecting a legitimate
/// collapse wave that has since changed the terrain under the stationary art.
pub fn validate(r: &Run) -> Result<(), String> {
    for f in &r.floors {
        let depth = crate::fast_mode::display_depth(r,f.depth);
        let valid = match &f.apollyon_landmark {
            crate::Field::Missing => !crate::apollyon::current(r) || (depth != 30. && depth != 40.),
            crate::Field::Null => false,
            crate::Field::Value(l) if crate::apollyon::current(r) => {
                let w=f.width();
                match *l {
                    Landmark::Pearl { altar, effigy } => depth == 30. && w > 0
                        && altar < f.tiles.len() && effigy < f.tiles.len()
                        && (altar%w).abs_diff(effigy%w)+(altar/w).abs_diff(effigy/w)==1,
                    Landmark::Portal { at } => depth == 40. && at < f.tiles.len(),
                }
            },
            _ => false,
        };
        if !valid { return Err("Invalid Apollyon landmark".into()); }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Field;

    fn map(depth: f64) -> Floor {
        let mut tiles = vec!["wall".to_string(); 9*9];
        for y in 1..6 {
            for x in 1..8 {
                tiles[y*9+x] = "floor".into();
            }
        }
        tiles[10] = "up".into();
        Floor { depth, width: 9.0.into(), height: 9.0.into(), tiles, ..Default::default() }
    }

    fn route() -> Run {
        Run { simulation_revision: Field::Value(52.), apollyon_route_birth: Field::Value(true), ..Default::default() }
    }

    #[test]
    fn altar_is_in_front_of_effigy_and_obeys_reserved_cells() {
        let r = route();
        let mut f = map(30.);
        let blocked = HashSet::from([5*9+7, 4*9+7]);
        let (x,y) = place(&r,&mut f,&blocked).unwrap().unwrap();
        let altar = y as usize*9+x as usize;
        assert_eq!(pearl_altar(&f), Some(altar));
        let effigy = pearl_effigy(&f).unwrap();
        assert_eq!(altar, effigy+9);
        for at in [altar,effigy,altar+9] {
            assert!(!blocked.contains(&at));
            assert_eq!(f.tiles[at], "floor");
        }
        assert_eq!(f.tiles[10],"up");
    }

    #[test]
    fn portal_persists_without_creating_a_chasm() {
        let mut f = map(40.);
        let r = route();
        assert!(place(&r,&mut f,&HashSet::new()).unwrap().is_none());
        let portal = portal_cell(&f).unwrap();
        assert!(reserved_cell(&f,portal));
        assert_eq!(f.tiles[portal],"floor");
        let decoded: Floor = serde_json::from_str(&serde_json::to_string(&f).unwrap()).unwrap();
        assert!(portal_at(&decoded,portal));
    }
}
