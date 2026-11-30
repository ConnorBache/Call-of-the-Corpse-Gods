//! Birth-versioned Pearl objective and terminal routes. Landmarks are inert
//! on old seeded campaigns, whose Administrator ending is kept intact.
use crate::{Field,Item,Run,engine::EngineError};
use serde::{Deserialize,Serialize};

pub const PEARL_NAME: &str="The Pearl of the Flesh";
pub const PEARL_EFFECT: &str="pearl-of-the-flesh";
pub const PEARL_FLOOR: u32=30;
pub const PORTAL_FLOOR: u32=40;
pub const ESCAPE_MESSAGE: &str="Collapsed the flesh and recovered the pearl!";
pub const HOME_MESSAGE: &str="You have achieved the most coveted status amongst avatars: You have found your way home.";
pub const PORTAL_CLOSED: &str="The portal is closed. It requires the Pearl of the Flesh.";

#[derive(Clone,Copy,Debug,PartialEq,Eq,Deserialize,Serialize)]
#[serde(rename_all="kebab-case")]
pub enum Ending { PearlRecovered, Home }

pub fn current(r:&Run)->bool {
    r.simulation_revision.as_ref()==Some(&52.) && r.apollyon_route_birth==Field::Value(true)
}
pub fn is_pearl(i:&Item)->bool {
    i.kind=="quest" && i.effect.as_ref().is_some_and(|e|e==PEARL_EFFECT)
}
pub fn has_pearl(r:&Run)->bool { current(r) && r.inventory.iter().any(is_pearl) }
pub fn make_pearl(id:f64)->Item {
    Item { id, name:PEARL_NAME.into(),kind:"quest".into(),glyph:"●".into(),
        effect:PEARL_EFFECT.to_string().into(),identified:true.into(),..Default::default() }
}
pub fn take_pearl(r:&mut Run)->Result<(),EngineError> {
    if !current(r) || r.depth!=f64::from(PEARL_FLOOR) || r.collapse.as_ref().is_some()
        || crate::dreamwalking::active(r) {
        return Err(EngineError("The Pearl cannot be taken from here.".into()));
    }
    let f=r.floor().ok_or_else(||EngineError("The Pearl floor is missing.".into()))?;
    let at=crate::portals::cell(f,r.player.x,r.player.y);
    if at.is_none() || at!=crate::apollyon_features::pearl_altar(f) {
        return Err(EngineError("The Pearl must be taken from its altar.".into()));
    }
    let origin=crate::apollyon_features::pearl_effigy(f)
        .ok_or_else(||EngineError("The Pearl effigy is missing.".into()))?;
    let id=r.inventory.iter().find(|i|is_pearl(i)).ok_or_else(||EngineError("The Pearl was not collected.".into()))?.id;
    crate::finale::begin_pearl_collapse(r,origin,id).map_err(EngineError)
}
pub(crate) fn portal_at(r:&Run,x:f64,y:f64)->bool {
    current(r) && r.depth==f64::from(PORTAL_FLOOR) && !crate::dreamwalking::active(r)
        && r.floor().is_some_and(|f|crate::portals::cell(f,x,y)
            .is_some_and(|at|crate::apollyon_features::portal_at(f,at)))
}
pub(crate) fn enter(r:&mut Run)->bool {
    if r.status!="playing" || !current(r) {return false;}
    if !has_pearl(r) {
        crate::engine::log(r,PORTAL_CLOSED,"player");
        return false;
    }
    if r.collapse.as_ref().is_none() {return false;}
    win(r,Ending::Home);
    true
}
pub(crate) fn win(r:&mut Run,e:Ending) {
    r.apollyon_ending=e.into();
    r.status="won".into();
    if let Some(c)=r.collapse.as_mut() {crate::mutation_journal::make_mut(c).escaped=true;}
    if let Some(s)=ending(r) {crate::engine::log(r,s,"player");}
}
pub fn ending(r:&Run)->Option<&'static str> {
    if !current(r) || r.status!="won" {return None;}
    Some(match r.apollyon_ending.as_ref()? {Ending::PearlRecovered=>ESCAPE_MESSAGE,Ending::Home=>HOME_MESSAGE})
}
pub(crate) fn validate(r:&Run)->Result<(),String> {
    if !r.apollyon_route_birth.is_missing() && (!current(r) || !crate::fast_mode::compressed(r)
        || !crate::encounter_cycle::current(r) || !crate::loot_redesign::current(r)) {
        return Err("Invalid Apollyon route birth policy".into());
    }
    let n=r.inventory.iter().filter(|i|is_pearl(i)).count();
    if n>1 || (n>0 && (!current(r) || !r.collapse.as_ref().is_some_and(|c|
        r.inventory.iter().any(|i|is_pearl(i)&&i.id==c.boss_id)))) {
        return Err("Invalid carried Pearl".into());
    }
    if current(r) && r.collapse.as_ref().is_some() && n!=1 {return Err("The Pearl collapse needs its Pearl".into());}
    // Other item predicates are only about carry classification. Validate the
    // single quest object against its physical altar at save/load boundaries.
    let altar=r.floors.iter().find(|f|f.depth==f64::from(PEARL_FLOOR))
        .and_then(|f|crate::apollyon_features::pearl_altar(f).map(|at|(f,at)));
    let mut ground_count=0;
    for (depth,ground) in &r.ground {
        for g in ground.iter().filter(|g|is_pearl(&g.item)) {
            ground_count+=1;
            if !current(r) || depth!="30" || altar.is_none_or(|(f,at)|
                crate::portals::cell(f,g.x,g.y)!=Some(at)) {
                return Err("The Pearl is not on its altar".into());
            }
        }
    }
    if current(r) && (n+ground_count!=usize::from(altar.is_some())) {
        return Err("The Apollyon route must have exactly one Pearl after floor 30 is generated".into());
    }
    if !r.apollyon_ending.is_missing() && (ending(r).is_none() || n!=1
        || !r.collapse.as_ref().is_some_and(|c|c.escaped)
        || match r.apollyon_ending.as_ref() {
            Some(Ending::Home)=>r.depth!=f64::from(PORTAL_FLOOR),
            Some(Ending::PearlRecovered)=>r.depth!=1.,
            None=>true,
        }) {
        return Err("Invalid Apollyon ending".into());
    }
    if current(r) && r.status=="won" && ending(r).is_none() {return Err("Missing Apollyon ending".into());}
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Command, engine, fast_mode, startup, storage};
    fn walk_to_feature(r:&mut Run,d:u32,at:usize) {
        r.depth=d.into();
        let w=r.floor().unwrap().width();
        r.player.x=(at%w) as f64;
        r.player.y=(at/w) as f64;
    }
    #[test]
    fn apollyon_new_route_and_seed_replay_do_not_use_legacy_depth_mapping() {
        let r=startup::create_avatar_run("0-5-11:apollyon-birth-proof").unwrap();
        assert!(current(&r));
        assert_eq!(r.floors[1].depth,2.);
        assert_eq!(fast_mode::maximum_display_depth(&r),40);
        let record=crate::replay::ReplayRecord::from_run(&r);
        let replay=crate::replay::ReplaySession::create(record,false).unwrap();
        assert_eq!(replay.engine.run.ground,r.ground);
        assert!(current(&replay.engine.run));
        assert!(crate::monster_spells::split_hemomancer(&replay.engine.run));
        let mut old_record = crate::replay::ReplayRecord::from_run(&r);
        assert!(crate::enemy_traits::gasser_cooldown_enabled(&replay.engine.run));
        assert!(crate::monster_ruin::child_ruin_enabled(&replay.engine.run));
        assert!(crate::enemy_traits::plain_spitter_enabled(&replay.engine.run));
        assert!(crate::screamer_schedule::twenty_enabled(&replay.engine.run));
        assert!(crate::enemy_traits::birther_twins_enabled(&replay.engine.run));
        assert!(crate::monster_ruin::all_ruin_enabled(&replay.engine.run));
        assert!(crate::witch::short_cooldowns(&replay.engine.run));
        assert!(crate::monster_spells::long_enemy_casts(&replay.engine.run));
        assert!(crate::monster_bombardier::cooldown_enabled(&replay.engine.run));
        assert!(crate::enemy_traits::plain_greater_chomper_enabled(&replay.engine.run));
        assert!(crate::enemy_traits::greater_spitter_cooldown_enabled(&replay.engine.run));
        assert!(crate::enemy_traits::greater_gasser_cooldown_enabled(&replay.engine.run));
        assert!(crate::screamer_schedule::greater_twenty_enabled(&replay.engine.run));
        assert!(crate::enemy_traits::greater_birther_twins_enabled(&replay.engine.run));
        assert!(crate::monster_grab::jet_cooldown_enabled(&replay.engine.run));
        assert!(crate::monster_horn::tricorn_spells_enabled(&replay.engine.run));
        assert!(crate::monster_horn::pentacorn_spells_enabled(&replay.engine.run));
        assert!(crate::monster_moon::valta_moonbeam_enabled(&replay.engine.run));
        assert!(crate::monster_horn::heptacorn_spells_enabled(&replay.engine.run));
        assert!(crate::revision52_dragon_flight::flight_cooldown_enabled(&replay.engine.run));
        assert!(crate::saidribee_queen::heartless_summons_enabled(&replay.engine.run));
        assert!(crate::enemy_energy::enabled(&replay.engine.run));
        assert_eq!(replay.engine.run.unspeak_cooldowns_birth, crate::Field::Value(true));
        old_record.unspeak_cooldowns_birth = crate::Field::Missing;
        old_record.no_enemy_energy_birth = crate::Field::Missing;
        let previous_replay = crate::replay::ReplaySession::create(old_record.clone(), false).unwrap();
        assert!(crate::saidribee_queen::heartless_summons_enabled(&previous_replay.engine.run));
        assert!(!crate::enemy_energy::enabled(&previous_replay.engine.run));
        old_record.heartless_summons_birth = crate::Field::Missing;
        let previous_replay = crate::replay::ReplaySession::create(old_record.clone(), false).unwrap();
        assert!(crate::revision52_dragon_flight::flight_cooldown_enabled(&previous_replay.engine.run));
        assert!(!crate::saidribee_queen::heartless_summons_enabled(&previous_replay.engine.run));
        old_record.dragon_flight_cooldown_birth = crate::Field::Missing;
        let previous_replay = crate::replay::ReplaySession::create(old_record.clone(), false).unwrap();
        assert!(crate::monster_horn::heptacorn_spells_enabled(&previous_replay.engine.run));
        assert!(!crate::revision52_dragon_flight::flight_cooldown_enabled(&previous_replay.engine.run));
        old_record.heptacorn_spells_birth = crate::Field::Missing;
        let previous_replay = crate::replay::ReplaySession::create(old_record.clone(), false).unwrap();
        assert!(crate::monster_moon::valta_moonbeam_enabled(&previous_replay.engine.run));
        assert!(!crate::monster_horn::heptacorn_spells_enabled(&previous_replay.engine.run));
        old_record.valta_moonbeam_birth = crate::Field::Missing;
        let previous_replay = crate::replay::ReplaySession::create(old_record.clone(), false).unwrap();
        assert!(crate::monster_horn::pentacorn_spells_enabled(&previous_replay.engine.run));
        assert!(!crate::monster_moon::valta_moonbeam_enabled(&previous_replay.engine.run));
        old_record.pentacorn_spells_birth = crate::Field::Missing;
        let previous_replay = crate::replay::ReplaySession::create(old_record.clone(), false).unwrap();
        assert!(crate::monster_horn::tricorn_spells_enabled(&previous_replay.engine.run));
        assert!(!crate::monster_horn::pentacorn_spells_enabled(&previous_replay.engine.run));
        old_record.tricorn_spells_birth = crate::Field::Missing;
        let previous_replay = crate::replay::ReplaySession::create(old_record.clone(), false).unwrap();
        assert!(crate::monster_grab::jet_cooldown_enabled(&previous_replay.engine.run));
        assert!(!crate::monster_horn::tricorn_spells_enabled(&previous_replay.engine.run));
        old_record.river_drake_jet_birth = crate::Field::Missing;
        let previous_replay = crate::replay::ReplaySession::create(old_record.clone(), false).unwrap();
        assert!(crate::enemy_traits::greater_birther_twins_enabled(&previous_replay.engine.run));
        assert!(!crate::monster_grab::jet_cooldown_enabled(&previous_replay.engine.run));
        old_record.greater_birther_twins_birth = crate::Field::Missing;
        let previous_replay = crate::replay::ReplaySession::create(old_record.clone(), false).unwrap();
        assert!(crate::screamer_schedule::greater_twenty_enabled(&previous_replay.engine.run));
        assert!(!crate::enemy_traits::greater_birther_twins_enabled(&previous_replay.engine.run));
        old_record.greater_screamer_cooldown_birth = crate::Field::Missing;
        let previous_replay = crate::replay::ReplaySession::create(old_record.clone(), false).unwrap();
        assert!(crate::enemy_traits::greater_gasser_cooldown_enabled(&previous_replay.engine.run));
        assert!(!crate::screamer_schedule::greater_twenty_enabled(&previous_replay.engine.run));
        old_record.greater_gasser_cooldown_birth = crate::Field::Missing;
        let previous_replay = crate::replay::ReplaySession::create(old_record.clone(), false).unwrap();
        assert!(crate::enemy_traits::greater_spitter_cooldown_enabled(&previous_replay.engine.run));
        assert!(!crate::enemy_traits::greater_gasser_cooldown_enabled(&previous_replay.engine.run));
        old_record.greater_spitter_cooldown_birth = crate::Field::Missing;
        let previous_replay = crate::replay::ReplaySession::create(old_record.clone(), false).unwrap();
        assert!(crate::enemy_traits::plain_greater_chomper_enabled(&previous_replay.engine.run));
        assert!(!crate::enemy_traits::greater_spitter_cooldown_enabled(&previous_replay.engine.run));
        old_record.greater_chomper_plain_birth = crate::Field::Missing;
        let previous_replay = crate::replay::ReplaySession::create(old_record.clone(), false).unwrap();
        assert!(crate::monster_bombardier::cooldown_enabled(&previous_replay.engine.run));
        assert!(!crate::enemy_traits::plain_greater_chomper_enabled(&previous_replay.engine.run));
        old_record.bombardier_cooldown_birth = crate::Field::Missing;
        let previous_replay = crate::replay::ReplaySession::create(old_record.clone(), false).unwrap();
        assert!(crate::monster_spells::long_enemy_casts(&previous_replay.engine.run));
        assert!(!crate::monster_bombardier::cooldown_enabled(&previous_replay.engine.run));
        old_record.long_enemy_casts_birth = crate::Field::Missing;
        let previous_replay = crate::replay::ReplaySession::create(old_record.clone(), false).unwrap();
        assert!(crate::witch::short_cooldowns(&previous_replay.engine.run));
        assert!(!crate::monster_spells::long_enemy_casts(&previous_replay.engine.run));
        old_record.witch_cooldowns_birth = crate::Field::Missing;
        let previous_replay = crate::replay::ReplaySession::create(old_record.clone(), false).unwrap();
        assert!(crate::monster_ruin::all_ruin_enabled(&previous_replay.engine.run));
        assert!(!crate::witch::short_cooldowns(&previous_replay.engine.run));
        old_record.zillennia_ruin_birth = crate::Field::Missing;
        let previous_replay = crate::replay::ReplaySession::create(old_record.clone(), false).unwrap();
        assert!(crate::enemy_traits::birther_twins_enabled(&previous_replay.engine.run));
        assert!(!crate::monster_ruin::all_ruin_enabled(&previous_replay.engine.run));
        old_record.birther_twins_birth = crate::Field::Missing;
        let previous_replay = crate::replay::ReplaySession::create(old_record.clone(), false).unwrap();
        assert!(crate::screamer_schedule::twenty_enabled(&previous_replay.engine.run));
        assert!(!crate::enemy_traits::birther_twins_enabled(&previous_replay.engine.run));
        old_record.screamer_twenty_birth = crate::Field::Missing;
        let previous_replay = crate::replay::ReplaySession::create(old_record.clone(), false).unwrap();
        assert!(crate::enemy_traits::plain_spitter_enabled(&previous_replay.engine.run));
        assert!(!crate::screamer_schedule::twenty_enabled(&previous_replay.engine.run));
        old_record.pale_spitter_plain_birth = crate::Field::Missing;
        let previous_replay = crate::replay::ReplaySession::create(old_record.clone(), false).unwrap();
        assert!(crate::monster_ruin::child_ruin_enabled(&previous_replay.engine.run));
        assert!(!crate::enemy_traits::plain_spitter_enabled(&previous_replay.engine.run));
        old_record.child_ruin_birth = crate::Field::Missing;
        let previous_replay = crate::replay::ReplaySession::create(old_record.clone(), false).unwrap();
        assert!(crate::enemy_traits::gasser_cooldown_enabled(&previous_replay.engine.run));
        assert!(!crate::monster_ruin::child_ruin_enabled(&previous_replay.engine.run));
        old_record.gasser_cooldown_birth = crate::Field::Missing;
        let previous_replay = crate::replay::ReplaySession::create(old_record.clone(), false).unwrap();
        assert!(crate::monster_spells::split_hemomancer(&previous_replay.engine.run));
        assert!(!crate::enemy_traits::gasser_cooldown_enabled(&previous_replay.engine.run));
        old_record.hemomancer_split_birth = crate::Field::Missing;
        let old_replay = crate::replay::ReplaySession::create(old_record, false).unwrap();
        assert!(current(&old_replay.engine.run));
        assert!(!crate::monster_spells::split_hemomancer(&old_replay.engine.run));
        let prior=startup::create_avatar_run_previous_cycle("0-5-11:apollyon-birth-proof").unwrap();
        assert!(!current(&prior)); assert_eq!(prior.floors[1].depth,3.);
        assert_eq!(fast_mode::maximum_display_depth(&prior),20);
    }
    #[test]
    #[ignore="full Apollyon route, Pearl pickup and both endings"]
    fn apollyon_full_pickup_save_and_ending_commands() {
        let mut r=startup::create_avatar_run("0-5-11:apollyon-gates-proof").unwrap();
        startup::ensure_floors(&mut r,40).unwrap();
        assert_eq!(r.floors.len(),40);
        let boss=r.actors_at(20.).iter().find(|a|crate::finale::is_boss(a)).unwrap().id;
        r.depth=20.;
        crate::engine::actor_mut_trusted(&mut r,boss).unwrap().hp=0.;
        engine::unpreventable_death(&mut r,boss,"fall").unwrap();
        assert!(r.collapse.is_missing());
        let portal=crate::apollyon_features::portal_cell(r.floors.last().unwrap()).unwrap();
        walk_to_feature(&mut r,40,portal);
        r.offers.clear();
        assert!(!engine::dispatch(&mut r,&Command::Descend).unwrap().took_turn);
        assert_eq!(r.status,"playing");
        let altar=crate::apollyon_features::pearl_altar(&r.floors[29]).unwrap();
        let origin=crate::apollyon_features::pearl_effigy(&r.floors[29]).unwrap();
        walk_to_feature(&mut r,30,altar);
        let cap=crate::inventory::carrying_capacity(&r).unwrap();
        assert_eq!(crate::inventory::collect_underfoot(&mut r,cap).unwrap(),1);
        assert!(has_pearl(&r) && r.collapse.as_ref().is_some());
        assert_eq!(r.floor().unwrap().tiles[origin],"chasm");
        assert_eq!(r.status,"playing");
        let s=storage::serialize(&r).unwrap();
        let mut upward=storage::deserialize(&s).unwrap();
        let entrance=crate::entrance::cell(&upward.floors[0]).unwrap();
        walk_to_feature(&mut upward,1,entrance);
        assert!(engine::dispatch(&mut upward,&Command::Ascend).unwrap().took_turn);
        assert_eq!(ending(&upward),Some(ESCAPE_MESSAGE));
        let mut downward=storage::deserialize(&s).unwrap();
        walk_to_feature(&mut downward,40,portal);
        assert!(engine::dispatch(&mut downward,&Command::Descend).unwrap().took_turn);
        assert_eq!(ending(&downward),Some(HOME_MESSAGE));
        assert_eq!(ending(&storage::deserialize(&storage::serialize(&downward).unwrap()).unwrap()),
            Some(HOME_MESSAGE));
    }
}
