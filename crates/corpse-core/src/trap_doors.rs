//! One wall lever controls a reversible group of Rooms First floor panels.
use crate::{Floor, Run};
use std::collections::{BTreeMap, BTreeSet};

pub fn lever_at(f: &Floor, at: usize) -> bool {
    f.tiles.get(at).is_some_and(|t| t == "wall")
        && f.rooms_first_trap_doors.as_ref().is_some_and(|map| map.contains_key(&at))
}

pub(crate) fn install(f: &mut Floor, sites: Vec<(usize, Vec<usize>)>) -> Result<(), String> {
    if sites.is_empty() { return Ok(()); }
    let count = sites.len();
    let map: BTreeMap<_,_> = sites.into_iter().collect();
    if map.len() != count || map.iter().any(|(&lever,cells)| {
        f.tiles.get(lever).is_none_or(|t|t!="wall")
            || cells.iter().any(|&at|f.tiles.get(at).is_none_or(|t|t!="floor"))
    }) {
        return Err("Invalid Trap Door terrain".into());
    }
    f.rooms_first_trap_doors = map.into();
    if !validate(f,true) { return Err("Invalid Trap Door placement".into()); }
    Ok(())
}

pub(crate) fn validate(f: &Floor, enabled: bool) -> bool {
    if f.rooms_first_trap_doors.is_missing() { return true; }
    let Some(map)=f.rooms_first_trap_doors.as_ref().filter(|map|enabled&&!map.is_empty())
        else { return false; };
    let Some(authored)=f.rooms_first_terrain.as_ref() else {return false;};
    let mut seen = BTreeSet::new();
    let w=f.width();
    w>1 && map.iter().all(|(&lever,cells)| {
        authored.get(lever).is_some_and(|t|t=="wall")
            && !crate::monster_cage::lever_at(f,lever)
            && cells.len()==4
            && cells[0]%w+1<w
            && cells[0].checked_add(w+1)==Some(cells[3])
            && cells[0].checked_add(w)==Some(cells[2])
            && cells[0].checked_add(1)==Some(cells[1])
            && cells.iter().all(|&at|seen.insert(at)&&authored.get(at).is_some_and(|t|t=="trap door"))
    })
}

/// The actual chasm is canonical and serialized. Don't reopen collapsed ground
/// or undo another terrain effect. Open underneath creatures using native falls.
pub(crate) fn pull(r: &mut Run, x: f64, y: f64) -> Result<bool,String> {
    if crate::dreamwalking::active(r) {return Ok(false);}
    let Some(f)=r.floor() else{return Ok(false);};
    let Some(lever)=crate::portals::cell(f,x,y).filter(|&at|lever_at(f,at))
        else{return Ok(false);};
    let depth=r.depth;
    let candidates:Vec<_>=f.rooms_first_trap_doors.as_ref().unwrap()[&lever].iter().copied()
        .filter(|&at| matches!(f.tiles[at].as_str(),"floor"|"chasm")
            && !crate::finale::collapsed(r,depth,at)
            && !f.revision50_temporary_terrain.as_ref().is_some_and(|ts|ts.iter().any(|t|t.cell==at))
            && !f.altered_chasms.as_ref().is_some_and(|m|m.contains_key(&at.to_string())))
        .collect();
    if candidates.is_empty() {return Ok(false);}
    let open = !candidates.iter().any(|&at|f.tiles[at]=="chasm");
    let falling:Vec<_>=if open {
        r.actors_at(depth).iter().filter(|a|crate::dreamwalking::contact_plane(r,a)
            && crate::portals::cell(f,a.x,a.y).is_some_and(|at|candidates.contains(&at))
            && !crate::travel::flying(r,a)).map(|a|a.id).collect()
    } else {Vec::new()};
    let player_falls=open && !crate::travel::flying(r,&r.player)
        && crate::portals::cell(f,r.player.x,r.player.y).is_some_and(|at|candidates.contains(&at));
    let f=r.floor_mut().unwrap();
    for at in candidates {f.tiles[at]=if open {"chasm"}else{"floor"}.into();}
    f.dirty=true;
    crate::engine::log(r,if open {"The trap doors swing open."}else{"The trap doors swing shut."},"player");
    let player_id=r.player.id;
    if !falling.is_empty() {crate::travel::fall_actors_one_level(r,depth,&falling,Some(player_id))?;}
    if player_falls {crate::travel::travel(r,1.,true,false)?;}
    Ok(true)
}

#[test]
fn trap_door_room_wall_bump_opens_saves_and_closes() {
    use crate::{engine::dispatch,model::Command};
    for i in 0..32 {
        let Ok(mut r)=crate::startup::create_avatar_run_rooms_first_native(&format!("trap-door-{i}")) else{continue;};
        let f=r.floor().unwrap();
        let Some((&lever,cells))=f.rooms_first_trap_doors.as_ref().and_then(|m|m.first_key_value())
            else{continue;};
        let cells=cells.clone();
        let w=f.width();
        let approach=crate::generation::reachable_without_braziers(f,None).into_iter()
            .find(|&p|crate::monster_cage::adjacent(p,lever,w)&&!cells.contains(&p)
                &&matches!(f.tiles[p].as_str(),"floor"|"grass")&&!f.doors.as_ref().is_some_and(|d|d.contains_key(&p.to_string())))
            .expect("Trap Door lever should be reachable without crossing its panels");
        let (x,y)=((approach%w)as f64,(approach/w)as f64);
        r.player.x=x;r.player.y=y;
        let cmd=Command::Move{dx:(lever%w)as f64-x,dy:(lever/w)as f64-y};
        assert!(cells.iter().all(|&p|r.floor().unwrap().tiles[p]=="floor"));
        assert!(dispatch(&mut r,&cmd).unwrap().took_turn);
        assert_eq!((r.player.x,r.player.y),(x,y));
        assert!(cells.iter().all(|&p|r.floor().unwrap().tiles[p]=="chasm"));
        let mut restored:Run=serde_json::from_slice(&serde_json::to_vec(&r).unwrap()).unwrap();
        assert!(dispatch(&mut restored,&cmd).unwrap().took_turn);
        let f=restored.floor().unwrap();
        assert!(cells.iter().all(|&p|f.tiles[p]=="floor"));
        assert_eq!(f.tiles[lever],"wall");
        return;
    }
    panic!("No Trap Door was installed on any sampled first floor");
}
