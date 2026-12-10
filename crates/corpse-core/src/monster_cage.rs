//! A Rooms First lever controls one grate, without becoming a walkable tile.
use crate::{Floor,Run};
use std::collections::BTreeSet;

pub(crate) fn adjacent(a:usize,b:usize,width:usize)->bool {
    (a%width).abs_diff(b%width)+(a/width).abs_diff(b/width)==1
}

pub fn lever_at(f:&Floor,cell:usize)->bool {
    f.rooms_first_cages.as_ref().is_some_and(|m|m.contains_key(&cell))
}

pub(crate) fn pending(f:&Floor,x:f64,y:f64)->bool {
    crate::portals::cell(f,x,y).and_then(|at|{
        (f.tiles[at]=="wall").then(||f.rooms_first_cages.as_ref()?.get(&at).copied()).flatten()
    }).is_some_and(|grate| f.tiles.get(grate).is_some_and(|t|t=="grate"))
}

// One map lookup and one scan of the floor's existing grate list; no RNG.
pub(crate) fn pull(r:&mut Run,x:f64,y:f64)->bool {
    if crate::dreamwalking::active(r) {return false;}
    let Some(f)=r.floor_mut() else {return false;};
    if !pending(f,x,y) {return false;}
    let lever=crate::portals::cell(f,x,y).unwrap();
    let grate=f.rooms_first_cages.as_ref().unwrap()[&lever];
    f.tiles[grate]="floor".into();
    if let Some(grates)=f.grates.as_mut() {grates.retain(|at|*at!=grate as f64);}
    f.dirty=true;
    crate::engine::log(r,"The grate rises into a slot in the ceiling.","player");
    true
}

pub(crate) fn validate(f:&Floor,enabled:bool)->bool {
    if f.rooms_first_cages.is_missing(){return true;}
    let Some(cages)=f.rooms_first_cages.as_ref().filter(|m|enabled&&!m.is_empty()) else {return false;};
    let mut bars=BTreeSet::new();
    let Some(original)=f.rooms_first_terrain.as_ref() else {return false;};
    cages.iter().all(|(&lever,&grate)| {
        original.get(lever).is_some_and(|s|s=="wall") && original.get(grate).is_some_and(|s|s=="grate")
            && adjacent(lever,grate,f.width()) && bars.insert(grate)
    })
}
