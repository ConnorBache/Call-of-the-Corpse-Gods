//! Rooms First lever-controlled, ordinary-environment fixtures.
use crate::{Floor,Run};
use serde::{Deserialize,Serialize};
use std::collections::{BTreeMap,BTreeSet};

#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Kind { Dark, Fire, Acid }

impl Kind {
    pub(crate) fn label(self)->&'static str {
        match self { Self::Dark=>"dark cleansing room",Self::Fire=>"fire cleansing room",
            Self::Acid=>"acid cleansing room" }
    }
    pub(crate) fn from_label(s:&str)->Option<Self> {
        [Self::Dark,Self::Fire,Self::Acid].into_iter().find(|kind|kind.label()==s)
    }
    pub(crate) fn source_tile(self)->&'static str {
        match self {Self::Dark=>"cleansing dark vent",Self::Fire=>"cleansing fire vent",Self::Acid=>"acid"}
    }
}
pub(crate) fn kinds(biome:usize)->&'static [Kind] {
    use Kind::*;
    match biome { 0=>&[Fire], 10|12|13=>&[Fire,Acid,Dark], 11=>&[Fire,Acid], _=>&[] }
}
#[derive(Debug,Clone,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Room {
    pub kind:Kind,
    pub source:usize,
    pub ignition:Option<usize>,
    pub area:usize,
    pub active:bool,
    #[serde(default)]
    pub acid:crate::cleansing_acid::State,
}
#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Site {
    pub lever:usize, pub kind:Kind, pub source:usize, pub ignition:Option<usize>, pub area:usize,
}

pub fn lever_at(f:&Floor,at:usize)->bool {
    f.tiles.get(at).is_some_and(|t|t=="wall")
        &&f.rooms_first_cleansing_rooms.as_ref().is_some_and(|m|m.contains_key(&at))
}
pub(crate) fn fixtures(f:&Floor)->impl Iterator<Item=usize>+'_ {
    f.rooms_first_cleansing_rooms.as_ref().into_iter().flat_map(|m|m.iter()
        .flat_map(|(&lever,room)|[Some(lever),Some(room.source),room.ignition].into_iter().flatten()))
}
pub(crate) fn fixture_at(f:&Floor,at:usize)->Option<(&'static str,&'static str,&'static str,&'static str)> {
    let map=f.rooms_first_cleansing_rooms.as_ref()?;
    if lever_at(f,at) {
        let room=&map[&at];
        return Some((crate::hazard_memory::lever_glyph(room.active),"#eeae60",match room.kind {
            Kind::Dark=>"Dark cleansing lever",Kind::Fire=>"Fire cleansing lever",Kind::Acid=>"Acid cleansing lever",
        },if room.active {"The cleansing lever is on."}else{"The cleansing lever is off."}));
    }
    let kind=f.rooms_first_terrain.as_ref()?.get(at)?.as_str();
    if f.tiles[at]!="floor" || !matches!(kind,"cleansing dark vent"|"cleansing fire vent"){return None;}
    let room=map.values().find(|room|room.source==at)?;
    Some(("=",if room.kind==Kind::Dark {"#b497d8"}else{"#e6a272"},
        if room.kind==Kind::Dark {"Everdark vent"}else{"Flammable gas vent"},
        if room.active {"Gas flows from the vent."}else{"The vent is inactive."}))
}
pub(crate) fn install(f:&mut Floor,sites:Vec<Site>)->Result<(),String> {
    if sites.is_empty(){return Ok(());}
    let mut map=BTreeMap::new();
    for Site{lever,kind,source,ignition,area} in sites {
        if map.insert(lever,Room{kind,source,ignition,area,active:false,acid:Default::default()}).is_some(){
            return Err("Repeated Cleansing Room lever".into());
        }
    }
    f.rooms_first_cleansing_rooms=map.into();
    if !validate(f,true) {return Err("Invalid Cleansing Room placement".into());}
    let fire:Vec<_>=f.rooms_first_cleansing_rooms.as_ref().unwrap().values().filter_map(|r|r.ignition).collect();
    let w=f.width();
    for at in fire {
        f.permanent_fire.get_or_insert_with(Vec::new).push(at as f64);
        f.light_sources.get_or_insert_with(Vec::new).push(crate::FloorLightSourcesEntry{
            x:(at%w)as f64,y:(at/w)as f64,power:100.,falloff:10.,kind:"brazier".to_string().into()
        });
        let e=crate::environment::initialize(f)?;
        e.fire[at]=1.;
        e.fire_kind.as_mut().unwrap()[at]=Some("brazier".into());
        e.fire_fresh.as_mut().unwrap()[at]=true;
    }
    Ok(())
}
pub(crate) fn validate(f:&Floor,enabled:bool)->bool {
    if f.rooms_first_cleansing_rooms.is_missing(){return true;}
    let Some(map)=f.rooms_first_cleansing_rooms.as_ref().filter(|map|enabled&&!map.is_empty()) else{return false;};
    let Some(authored)=f.rooms_first_terrain.as_ref() else{return false;};
    let mut used=BTreeSet::new();
    map.iter().all(|(&lever,r)| {
        authored.get(lever).is_some_and(|s|s=="wall") && used.insert(lever)
        && !crate::trap_doors::lever_at(f,lever) && !crate::monster_cage::lever_at(f,lever)
        && authored.get(r.source).is_some_and(|t|t==r.kind.source_tile())
        && used.insert(r.source) && (1..=f.tiles.len()).contains(&r.area)
        && r.ignition.is_some()==(r.kind==Kind::Fire)
        && r.ignition.is_none_or(|at|used.insert(at)&&authored.get(at).is_some_and(|t|t=="cleansing brazier"))
        && r.acid.validate(f,r.source,r.area)
    })
}
pub(crate) fn pull(r:&mut Run,x:f64,y:f64)->bool {
    if crate::dreamwalking::active(r){return false;}
    let Some(f)=r.floor_mut() else{return false;};
    let Some(at)=crate::portals::cell(f,x,y).filter(|&at|lever_at(f,at)) else{return false;};
    let room=f.rooms_first_cleansing_rooms.as_mut().unwrap().get_mut(&at).unwrap();
    room.active = !room.active;
    f.dirty=true;
    let message=match (room.kind,room.active) {
        (Kind::Dark,true)=>"The vent begins releasing Everdark.",
        (Kind::Fire,true)=>"The vent begins releasing flammable gas.",
        (Kind::Acid,true)=>"Acid wells up and starts to spread.",
        (Kind::Dark|Kind::Fire,false)=>"The vent shuts off.",
        (Kind::Acid,false)=>"The acid starts to recede.",
    };
    crate::engine::log(r,message,"player");
    true
}
pub(crate) fn dynamic(f:&Floor)->bool {
    f.rooms_first_cleansing_rooms.as_ref().is_some_and(|m|
        m.values().any(|r|r.active || r.acid.drying()))
}
pub(crate) fn tick(r:&mut Run)->Result<(),String> {
    if crate::dreamwalking::context_dream(r) {return Ok(());}
    let Some(f)=r.floor() else{return Ok(());};
    let Some(map)=f.rooms_first_cleansing_rooms.as_ref() else{return Ok(());};
    let gas:Vec<_>=map.values().filter(|r|r.active&&r.kind!=Kind::Acid)
        .map(|room|(room.source,room.kind,room.area)).collect();
    crate::cleansing_gas::tick(r,&gas)?;
    crate::cleansing_acid::tick(r)
}

#[test]
fn cleansing_room_wall_bump_toggles_and_survives_save() {
    use crate::{engine::dispatch, model::Command};
    for i in 0..32 {
        let Ok(mut r)=crate::startup::create_avatar_run_rooms_first_native(&format!("cleansing-room-{i}"))else{continue;};
        let f=r.floor().unwrap();
        let Some((&lever,room))=f.rooms_first_cleansing_rooms.as_ref().and_then(|m|m.iter()
            .find(|(_,z)|z.kind==Kind::Fire))else{continue;};
        let w=f.width();
        let source=room.source;
        let fire=room.ignition.unwrap();
        let access=crate::generation::reachable_without_braziers(f,None);
        let Some(face)=crate::generation::cardinal_neighbors(lever,w,f.height()).into_iter()
            .find(|&p|access.contains(&p)&&f.tiles[p]=="floor"&&p!=source&&p!=fire
                && !r.actors_at(r.depth).iter().any(|a|a.y as usize*w+a.x as usize==p))
            else{continue;};
        assert!(!room.active);
        assert_eq!(fixture_at(f, lever).unwrap().0, "/");
        assert!(f.permanent_fire.as_ref().unwrap().contains(&(fire as f64)));
        assert_eq!(f.environment.as_ref().unwrap().fire_kind.as_ref().unwrap()[fire].as_deref(),Some("brazier"));
        let (x,y)=((face%w)as f64,(face/w)as f64);
        r.player.x=x;r.player.y=y;
        let bump=Command::Move{dx:(lever%w)as f64-x,dy:(lever/w)as f64-y};
        assert!(dispatch(&mut r,&bump).unwrap().took_turn);
        assert_eq!((r.player.x,r.player.y),(x,y));
        assert!(r.floor().unwrap().rooms_first_cleansing_rooms.as_ref().unwrap()[&lever].active);
        assert_eq!(fixture_at(r.floor().unwrap(), lever).unwrap().0, "\\");
        let mut saved=crate::storage::deserialize(&crate::storage::serialize(&r).unwrap()).unwrap();
        assert!(dispatch(&mut saved,&bump).unwrap().took_turn);
        assert!(!saved.floor().unwrap().rooms_first_cleansing_rooms.as_ref().unwrap()[&lever].active);
        assert_eq!(fixture_at(saved.floor().unwrap(), lever).unwrap().0, "/");
        return;
    }
    panic!("No reachable Fire Cleansing lever on sampled native first floors");
}
