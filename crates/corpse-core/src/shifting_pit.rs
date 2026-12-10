//! Deterministic, reversible chasm overlays for Rooms First Shifting Pits.
use crate::{Field, Floor, Run};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Pit {
    pub center:usize,
    pub radius:u8,
    /// True until opening reaches radius 3, false until closing reaches radius 1.
    pub growing:bool,
    pub next_change:Option<u64>,
    pub cycle:u64,
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    protected:Vec<usize>,
    #[serde(default,skip_serializing_if="BTreeMap::is_empty")]
    covered:BTreeMap<usize,String>,
}

impl Pit {
    pub fn covers(&self,at:usize)->bool {self.covered.contains_key(&at)}
    pub fn covered_cells(&self)->impl Iterator<Item=usize>+'_ {self.covered.keys().copied()}
}
pub fn covering(f:&Floor,at:usize)->Option<&Pit>{
    f.rooms_first_shifting_pits.as_ref()?.iter().find(|p|p.covers(at))
}
pub(crate) fn structural(tile:&str)->bool {
    matches!(tile,"wall"|"tree"|"door"|"up"|"down"|"pit"|"upstairs"|"downstairs"|"metal grate"|"grate"|"wall vent")
}
pub(crate) fn disk(f:&Floor,center:usize,radius:u8)->BTreeSet<usize>{
    let w=f.width();let h=f.height();
    if w==0 || center>=f.tiles.len(){return BTreeSet::new();}
    let x=(center%w) as i32;let y=(center/w) as i32;let r=i32::from(radius);
    (-r..=r).flat_map(move|dy|(-r..=r).filter_map(move|dx|{
        let qx=x+dx;let qy=y+dy;
        (dx.abs()+dy.abs()<=r && qx>=0 && qy>=0 && qx<w as i32 && qy<h as i32)
            .then(||qy as usize*w+qx as usize)
    })).collect()
}

pub(crate) fn install(f:&mut Floor,sites:&[(usize,Vec<usize>)])->Result<(),String>{
    if sites.is_empty(){return Ok(());}
    let mut pits=Vec::new();
    for (center,protected) in sites{
        if *center>=f.tiles.len() || !protected.windows(2).all(|w|w[0]<w[1])
            || protected.iter().any(|&i|i>=f.tiles.len()){
            return Err("Malformed Shifting Pit site".into());
        }
        let mut p=Pit{center:*center,radius:1,growing:true,next_change:None,cycle:0,protected:protected.clone(),covered:BTreeMap::new()};
        let entries=disk(f,*center,1);
        if !entries.contains(center) {return Err("Missing Shifting Pit center".into());}
        for at in entries {
            if structural(&f.tiles[at]) || p.protected.binary_search(&at).is_ok(){continue;}
            if pits.iter().any(|other:&Pit|other.covers(at)){return Err("Overlapping Shifting Pits".into());}
            p.covered.insert(at,std::mem::replace(&mut f.tiles[at],"chasm".into()));
        }
        if !p.covers(*center){return Err("Protected Shifting Pit center".into());}
        pits.push(p);
    }
    f.rooms_first_shifting_pits=Field::Value(pits);
    f.dirty=true;
    Ok(())
}

/// O(P * 25 log 25), bounds plus strictly disjoint radius disks.
pub(crate) fn validate(f:&Floor,enabled:bool)->bool {
    if f.rooms_first_shifting_pits.is_missing(){return true;}
    if !enabled{return false;}
    let Some(pits)=f.rooms_first_shifting_pits.as_ref()else{return false;};
    let mut used=BTreeSet::new();
    !pits.is_empty() && pits.len()<=13 && pits.iter().all(|p|{
        if p.center>=f.tiles.len() || !(1..=3).contains(&p.radius)
            || (p.radius==1&&!p.growing) || (p.radius==3&&p.growing)
            || !p.protected.windows(2).all(|w|w[0]<w[1]) || p.protected.iter().any(|&at|at>=f.tiles.len())
            || !p.covers(p.center){return false;}
        let area=disk(f,p.center,p.radius);
        p.covered.iter().all(|(&at,t)|area.contains(&at) && used.insert(at)
            && p.protected.binary_search(&at).is_err() && !structural(t)
            && crate::rooms_first::valid_shifting_substrate(t))
    })
}

fn interval(seed:&str,depth:f64,center:usize,cycle:u64)->u64{
    let mut h=0xcbf29ce484222325_u64;
    for v in seed.bytes().chain(depth.to_bits().to_le_bytes()).chain((center as u64).to_le_bytes()).chain(cycle.to_le_bytes()){
        h=(h^u64::from(v)).wrapping_mul(0x100000001b3);
    }
    // Avalanche similar coordinates/cycles before mapping to six durations.
    h=(h^(h>>30)).wrapping_mul(0xbf58476d1ce4e5b9);
    h=(h^(h>>27)).wrapping_mul(0x94d049bb133111eb);
    10+(h^(h>>31))%6
}
/// Returns true while the waking floor has clocks that need exact ticks.
pub(crate) fn active(f:&Floor)->bool{f.rooms_first_shifting_pits.as_ref().is_some_and(|p|!p.is_empty())}

/// Progress one world tick. Pending attempts consume no new interval, terrain
/// mutation, or global RNG. Actor occupancy is only checked on a due step.
pub fn tick(r:&mut Run)->Result<(),String>{tick_with_falls(r,&[])}
pub(crate) fn tick_with_falls(r:&mut Run,pending_falls:&[f64])->Result<(),String>{
    if crate::dreamwalking::context_dream(r) {return Ok(());}
    let Some(f)=r.floor()else{return Ok(());};
    let Some(pits)=f.rooms_first_shifting_pits.as_ref()else{return Ok(());};
    let now=r.tick as u64;
    if !pits.iter().any(|p|p.next_change.is_none_or(|due|now>=due)){return Ok(());}
    let count=pits.len();
    for j in 0..count{
        let f=r.floor().ok_or("Missing Shifting Pit floor")?;
        let p=&f.rooms_first_shifting_pits.as_ref().unwrap()[j];
        let Some(due)=p.next_change else {
            let next=now.saturating_sub(1)+interval(&r.seed,r.depth,p.center,p.cycle);
            r.floor_mut().unwrap().rooms_first_shifting_pits.as_mut().unwrap()[j].next_change=Some(next);
            continue;
        };
        if now<due {continue;}
        let radius=if p.growing {p.radius+1}else{p.radius-1};
        let area=disk(f,p.center,radius);
        let expand:Vec<_>=area.iter().copied().filter(|&at| p.growing && !p.covers(at)
            && !structural(&f.tiles[at]) && p.protected.binary_search(&at).is_err()
            && covering(f,at).is_none() && !f.doors.as_ref().is_some_and(|d|d.contains_key(&at.to_string()))
            && !f.revision50_temporary_terrain.as_ref().is_some_and(|ts|ts.iter().any(|t|t.cell==at))).collect();
        let release:Vec<_>=p.covered.keys().copied().filter(|at|!area.contains(at)).collect();
        let dangerous=|at| (expand.contains(&at)&&f.tiles[at]!="chasm")
            || (release.contains(&at)&&p.covered[&at]=="chasm"&&f.tiles[at]!="chasm");
        let w=f.width();
        let blocks=std::iter::once(&r.player).chain(r.actors_at(r.depth)).any(|a|{
            !a.dead.value_or(false) && a.hp>0. && !crate::revision50_nightmares::is_decoy(a)
                && crate::dreamwalking::contact_plane(r,a)
                && a.x>=0. && a.y>=0. && a.x<w as f64 && a.y<f.height() as f64
                && dangerous(a.y as usize*w+a.x as usize)
                && (!crate::travel::flying(r,a)||pending_falls.contains(&a.id))
        });
        if blocks{continue;}
        let cycle=p.cycle.saturating_add(1);
        let next=now+interval(&r.seed,r.depth,p.center,cycle);
        let f=r.floor_mut().ok_or("Missing Shifting Pit floor")?;
        let p=&mut f.rooms_first_shifting_pits.as_mut().unwrap()[j];
        for at in release {
            let prior=p.covered.remove(&at).unwrap();
            // A later genuinely structural change always takes precedence.
            if !structural(&f.tiles[at]){f.tiles[at]=prior;}
        }
        for at in expand{p.covered.insert(at,std::mem::replace(&mut f.tiles[at],"chasm".into()));}
        p.radius=radius;
        if radius==1 {p.growing=true;} else if radius==3 {p.growing=false;}
        p.cycle=cycle;
        p.next_change=Some(next);
        f.dirty=true;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn shifting_pit_radius_three_excludes_the_four_diagonal_edge_tiles() {
        let f=Floor{width:9.0.into(),height:9.0.into(),depth:1.0,tiles:vec!["floor".into();81],..Default::default()};
        assert_eq!([1,2,3].map(|radius|disk(&f,40,radius).len()),[5,13,25]);
        let largest=disk(&f,40,3);
        assert!([13,37,43,67].into_iter().all(|at|largest.contains(&at)));
        assert!([20,24,56,60].into_iter().all(|at|!largest.contains(&at)));
    }
    #[test]
    fn shifting_pit_retries_restores_and_clips() {
        let mut f=Floor{width:9.0.into(),height:9.0.into(),depth:1.0,tiles:vec!["floor".into();81],..Default::default()};
        f.tiles[42]="acid".into(); f.tiles[22]="wall".into();
        let mut doors=indexmap::IndexMap::new();
        doors.insert("38".into(),crate::FloorDoorsEntry::default());
        f.doors=doors.into();
        install(&mut f,&[(40,vec![58])]).unwrap();
        let mut r=Run{seed:"shifting-pit-regression".into(),depth:1.,tick:1.,player:crate::Actor{x:6.,y:4.,hp:100.,..Default::default()},floors:vec![Arc::new(f)],..Default::default()};
        fn pit(r:&Run)->&Pit{&r.floor().unwrap().rooms_first_shifting_pits.as_ref().unwrap()[0]}
        tick(&mut r).unwrap();
        assert_eq!(pit(&r).covered_cells().count(),5);
        let due=pit(&r).next_change.unwrap();
        assert!((10..=15).contains(&due));
        r.tick=due as f64;
        tick(&mut r).unwrap();assert_eq!(pit(&r).radius,1);assert_eq!(pit(&r).next_change,Some(due));
        r.tick+=1.;r.player.x=0.;r.player.y=0.;
        tick(&mut r).unwrap();assert_eq!(pit(&r).radius,2);
        assert_eq!(r.floor().unwrap().tiles[42],"chasm");
        assert_eq!(r.floor().unwrap().tiles[38],"floor");
        assert_eq!(r.floor().unwrap().tiles[22],"wall");
        assert_eq!(r.floor().unwrap().tiles[58],"floor");
        for radius in [3,2,1]{
            let now=r.tick as u64;
            let due=pit(&r).next_change.unwrap();
            assert!((10..=15).contains(&(due-now)));
            r.tick=due as f64;tick(&mut r).unwrap();assert_eq!(pit(&r).radius,radius);
        }
        let f=r.floor().unwrap();
        assert_eq!(f.tiles[42],"acid");
        assert!(validate(f,true));assert!(!validate(f,false));
        let copy:Floor=serde_json::from_slice(&serde_json::to_vec(f).unwrap()).unwrap();
        assert_eq!(f.rooms_first_shifting_pits,copy.rooms_first_shifting_pits);
    }
}
