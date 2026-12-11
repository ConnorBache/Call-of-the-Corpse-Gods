//! Living doors keep one serialized future event each and otherwise use
//! normal door collision, lighting, gas, vision and memory.
use crate::{Floor, Run};
use crate::turn_schedule::{Deadline, EventKey, Schedule};
use std::collections::{BTreeMap, BTreeSet, HashSet};

pub const MATERIAL: &str = "Sphincter";
const EVENT: u32 = 1;
const PHASE: u16 = 0;
fn key(at: usize) -> EventKey {
    EventKey { scope: 0, owner: at as u64, kind: EVENT, channel: 0 }
}
fn deadline(tick: u64) -> Deadline { Deadline { tick, phase: PHASE } }
fn interval(seed: &str, depth: u64, at: usize, tick: u64) -> u64 {
    20 + u64::from(crate::rng::seed_hash(&format!("{seed}:{depth}:{at}:{tick}:sphincter"))) % 11
}
fn schedule(queue: &mut Schedule<usize>, at: usize, due: u64) -> Result<(), String> {
    queue.schedule(key(at), deadline(due), at as u64, at)
        .map(|_| ()).map_err(|_| "Sphincter event counter exhausted".into())
}
pub(crate) fn marked(f: &Floor, at: usize) -> bool {
    f.rooms_first_materials.as_ref().and_then(|m|m.get(at))
        .and_then(Option::as_deref)==Some(MATERIAL)
}
pub(crate) fn closed_at(f: &Floor, at: usize) -> bool {
    marked(f, at) && f.doors.as_ref().and_then(|ds|ds.get(&at.to_string())).is_some_and(|d|!d.open)
}
pub(crate) fn dynamic(f: &Floor) -> bool {
    f.sphincter_schedule.as_ref().is_some_and(|q|!q.is_empty())
}
/// Post-pass after landmark reconciliation: at most one surviving,
/// unoccupied room mouth per Belly partition. Seed-local and RNG-neutral.
pub(crate) fn install<'a>(
    f: &mut Floor, seed: &str, now: u64,
    rooms: impl IntoIterator<Item=(usize, &'a [[usize; 2]])>,
    blocked: &HashSet<usize>,
) -> Result<(), String> {
    let Some(doors)=f.doors.as_ref() else{return Ok(());};
    if doors.is_empty(){return Ok(());}
    let w=f.width();
    let mut by_partition: BTreeMap<usize,BTreeSet<usize>> = BTreeMap::new();
    for (partition,cells) in rooms {
        for &[x,y] in cells {
            if x>=w || y>=f.height(){return Err("Belly room cell outside floor".into());}
            let at=y*w+x;
            for candidate in std::iter::once(at).chain(crate::generation::cardinal_neighbors(at,w,f.height())) {
                if !blocked.contains(&candidate) && doors.contains_key(&candidate.to_string()) {
                    by_partition.entry(partition).or_default().insert(candidate);
                }
            }
        }
    }
    let mut selected = BTreeSet::new();
    for (partition,candidates) in by_partition {
        let remaining:Vec<_>=candidates.difference(&selected).copied().collect();
        if !remaining.is_empty() {
            let roll=crate::rng::seed_hash(&format!("{seed}:{}:{partition}:sphincter-mouth",f.depth)) as usize;
            selected.insert(remaining[roll%remaining.len()]);
        }
    }
    if selected.is_empty(){return Ok(());}
    let materials=f.rooms_first_materials.as_mut().ok_or("Missing Rooms First material map")?;
    let doors=f.doors.as_mut().unwrap();
    let mut queue=Schedule::default();
    for at in selected {
        materials[at]=Some(MATERIAL.into());
        doors[&at.to_string()].open=true;
        schedule(&mut queue,at,now+interval(seed,f.depth as u64,at,now))?;
    }
    f.sphincter_schedule=queue.into();
    f.dirty=true;
    Ok(())
}
pub(crate) fn validate(f: &Floor, enabled: bool) -> bool {
    if f.sphincter_schedule.is_missing(){return true;}
    f.sphincter_schedule.as_ref().is_some_and(|q| enabled && q.iter().all(|e|
        e.handle.key==key(e.payload) && e.order==e.payload as u64
        && e.deadline.phase==PHASE && e.deadline.tick>=20 && marked(f,e.payload)))
}
/// No-due cached deadline check O(1); only a closing door with a due event
/// examines occupants. Occupied mouths defer one turn without rolling. An
/// actual transition immediately commits its new 20–30-turn deadline.
pub(crate) fn tick(r: &mut Run) -> Result<(), String> {
    if crate::dreamwalking::context_dream(r){return Ok(());}
    let now=r.tick as u64;
    if !r.floor().and_then(|f|f.sphincter_schedule.as_ref())
        .and_then(|q|q.next_deadline()).is_some_and(|d|d.tick<=now) {return Ok(());}
    loop {
        let Some(event)=r.floor_mut().unwrap().sphincter_schedule.as_mut().unwrap()
            .pop_through(deadline(now)) else{break;};
        let at=event.payload;
        let f=r.floor().unwrap();
        let cell=at.to_string();
        let Some(open)=f.doors.as_ref().and_then(|m|m.get(&cell)).map(|d|d.open) else{continue;};
        let occupied=open && std::iter::once(&r.player).chain(r.actors_at(r.depth))
            .any(|a| a.hp>0. && !a.dead.value_or(false) && crate::dreamwalking::contact_plane(r,a)
                && crate::portals::cell(f,a.x,a.y)==Some(at));
        let due=if occupied {now+1} else {now+interval(&r.seed,r.depth as u64,at,now)};
        let f=r.floor_mut().unwrap();
        if !occupied {
            f.doors.as_mut().unwrap()[&cell].open=!open;
            f.dirty=true;
        }
        schedule(f.sphincter_schedule.as_mut().unwrap(),at,due)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn living_event_preserves_deadline_then_blocks_and_reopens() {
        let mut r:Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        let (px,py)=(r.player.x,r.player.y);
        let (x,y)=(px+1.,py);
        let at=crate::portals::cell(r.floor().unwrap(),x,y).unwrap();
        {
            let f=r.floor_mut().unwrap();f.tiles[at]="floor".into();
            f.doors.get_or_insert_with(Default::default).insert(at.to_string(),Default::default());
            f.rooms_first_materials=vec![None;f.tiles.len()].into();
            install(f,"test",0,[(4,&[[x as usize,y as usize]][..])],&HashSet::new()).unwrap();
            assert!(marked(f,at) && !closed_at(f,at));
            crate::environment::settle_doors(f,[]);
            assert!(!closed_at(f,at));
        }
        let next=|r:&Run|r.floor().unwrap().sphincter_schedule.as_ref().unwrap().next_deadline().unwrap().tick;
        let first=next(&r);
        assert!((20..=30).contains(&first));
        r.tick=(first-1)as f64;
        tick(&mut r).unwrap();
        assert!(!closed_at(r.floor().unwrap(),at));
        let mut r:Run=serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert_eq!(next(&r),first);
        r.tick=first as f64;
        r.player.x=x;r.player.y=y;
        tick(&mut r).unwrap();
        assert!(!closed_at(r.floor().unwrap(),at));
        assert_eq!(next(&r),first+1);
        r.player.x=px;r.player.y=py;
        r.tick+=1.;
        tick(&mut r).unwrap();
        assert!(closed_at(r.floor().unwrap(),at));
        assert!(!crate::engine::actor_passable(&r,&r.player,x,y));
        assert!(!crate::travel::passable(&r,&r.player,x,y));
        assert!(!crate::environment::open_door(r.floor_mut().unwrap(),at));
        let second=next(&r);
        assert!((20..=30).contains(&(second-first-1)));
        r.tick=second as f64;
        tick(&mut r).unwrap();
        assert!(!closed_at(r.floor().unwrap(),at));
        assert!(crate::engine::actor_passable(&r,&r.player,x,y));
    }

    #[test]
    fn living_generation_limits_each_belly_partition() {
        let mut r:Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        let f=r.floor_mut().unwrap(); let w=f.width();
        let candidate=[(3,3),(5,3),(6,6),(9,6)];
        for (x,y) in candidate { f.doors.get_or_insert_with(Default::default)
            .insert((x+y*w).to_string(),Default::default()); }
        f.rooms_first_materials=vec![None;f.tiles.len()].into();
        let a=[[3,3],[5,3]];let b=[[6,6]];
        install(f,"test",10,[(2,&a[..]),(4,&b[..])],&HashSet::new()).unwrap();
        assert_eq!(f.sphincter_schedule.as_ref().unwrap().len(),2);
        assert!(marked(f,6+6*w));
        assert!(!marked(f,9+6*w));
        assert!(validate(f,true));
    }
}

#[cfg(test)]
#[test]
fn sphincters_are_installed_through_native_population() {
    for n in 0..6 {
        let Ok(mut r)=crate::startup::create_avatar_run_rooms_first_native(&format!("sphincter-native-{n}"))
            else {continue;};
        if crate::startup::ensure_floors(&mut r,27).is_err(){continue;}
        assert!(r.rooms_first_sphincters_birth.value_or(false));
        for f in &r.floors {
            let Some(q)=f.sphincter_schedule.as_ref().filter(|q|!q.is_empty())else{continue;};
            assert!(validate(f,true));
            assert!(q.iter().all(|e|!closed_at(f,e.payload)
                &&f.doors.as_ref().unwrap()[&e.payload.to_string()].open));
            return;
        }
    }
    panic!("No populated sphincters in sampled native Belly partitions");
}
