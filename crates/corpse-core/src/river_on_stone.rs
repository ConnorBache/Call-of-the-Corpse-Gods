//! Walls remain solid terrain with sparse per-cell HP, never scheduled actors.
use crate::{Actor, Field, Floor, Run, engine, movement};

pub const ID: &str = "pelian-i-came-for-you";
pub const NAME: &str = "River on Stone";
pub const DESCRIPTION: &str = "You can attack walls. They have 500 health.";
pub const HP: u16 = 500;

pub fn current(r: &Run) -> bool {
    r.simulation_revision.value_or(29.) >= 52. && r.river_on_stone_from.as_ref().is_some()
}

pub(crate) fn validate(r: &Run) -> Result<(), String> {
    if !r.river_on_stone_from.is_missing() &&
        (r.simulation_revision.value_or(29.) < 52.
            || r.river_on_stone_from.as_ref().is_some_and(|&n| n > r.replay.len())) {
        return Err("Invalid River on Stone command boundary".into());
    }
    for f in &r.floors {
        if f.river_wall_hp.as_ref().is_some_and(|entries| entries.iter()
            .any(|(&cell,&hp)| cell >= f.tiles.len() || hp == 0 || hp >= HP)) {
            return Err("Invalid River on Stone wall health".into());
        }
    }
    Ok(())
}

fn adopt(r: &mut Run, cursor: usize) {
    r.river_on_stone_from=cursor.into();
    r.player.active.retain(|id| id != ID);
    for key in ["cameTarget","cameFree","cameTurns"] {
        r.player.conditions.shift_remove(key);
    }
}

pub fn admit_current(r: &mut Run) -> Result<(), String> {
    validate(r)?;
    if r.simulation_revision.value_or(29.) >= 52. && r.river_on_stone_from.is_missing() {
        adopt(r,r.replay.len());
    }
    Ok(())
}

pub(crate) fn apply_replay_policy(r: &mut Run, policy: &Field<usize>, cursor: usize) {
    if r.simulation_revision.value_or(29.) < 52. { return; }
    if policy.as_ref() == Some(&cursor) { adopt(r,cursor); }
    else if cursor == 0 { r.river_on_stone_from = Field::Null; }
}

pub fn owned(r: &Run) -> bool {
    current(r) && r.player.abilities.iter().any(|a| a == ID)
}

/// Ordinary dungeon stone only; manufactured walls retain their existing rules.
/// O(M*K + P + T), over constructed modifications, links, and temporary terrain.
fn eligible(f: &Floor, at: usize) -> bool {
    if f.tiles.get(at).is_none_or(|tile| tile != "wall") { return false; }
    let (x,y) = (at % f.width(), at / f.width());
    !crate::borge::solid_at(f,x as f64,y as f64)
        && !crate::epidite::solid_at(f,x as f64,y as f64)
        && !crate::stone_seal_rules::contains(f,at)
        && crate::portals::pair_at(f,at).is_none()
        && f.revision50_temporary_terrain.as_ref().is_none_or(|v|v.iter().all(|t|t.cell!=at))
        && f.revision50_terrain.as_ref().is_none_or(|v|v.iter()
            .all(|m|!m.cells.contains(&crate::revision50_terrain::Cell{x:x as i32,y:y as i32})))
}

pub fn wall_health(r: &Run, f: &Floor, at: usize) -> Option<u16> {
    (owned(r) && eligible(f,at)
        && !crate::trap_doors::lever_at(f,at)
        && !crate::cleansing_rooms::lever_at(f,at)
        && !(r.rooms_first_trap_doors_birth.value_or(false) && crate::godbeast_interactions::wall_lever_at(f,at)))
        .then(|| f.river_wall_hp.as_ref()
        .and_then(|v|v.get(&at)).copied().unwrap_or(HP))
}

pub fn attack_damage(r: &Run, attacker: &Actor, variance: f64) -> f64 {
    let s = crate::combat::effective_stats(r,attacker);
    let base = crate::revision50_player_attack::with_offense_for_run(r,s.offense);
    crate::combat::ordinary_strike_damage_for_run(r,base,variance,0.,false,false)
}

/// A voluntary, adjacent melee attack cannot imbue a wall with creature statuses,
/// generate heart/corpse loot, or trigger effects that target an enemy creature.
pub(crate) fn bump(r: &mut Run, a: &Actor, x: f64, y: f64) -> bool {
    if a.id != r.player.id || !owned(r) || crate::dreamwalking::active(r)
        || engine::condition(a,"forcedMove") != 0.
        || (a.x-x).abs().max((a.y-y).abs()) != 1.
    { return false; }
    let Some(f)=r.floor() else { return false; };
    let Some(at)=crate::portals::cell(f,x,y) else { return false; };
    if wall_health(r,f,at).is_none() { return false; }
    if !movement::diagonal_step_allowed(&f.tiles,f.width(),
        movement::Point{x:a.x as i32,y:a.y as i32},movement::Point{x:x as i32,y:y as i32},
        a.active.iter().any(|id|id=="etill-phase-through")) { return false; }
    let offense=crate::combat::effective_stats(r,a).offense;
    let base=crate::revision50_player_attack::with_offense_for_run(r,offense);
    strike(r,x,y,base,1.,true)
}

pub(crate) fn strike(r:&mut Run,x:f64,y:f64,base:f64,multiplier:f64,melee:bool)->bool {
    let Some(f)=r.floor() else { return false; };
    let Some(at)=crate::portals::cell(f,x,y) else { return false; };
    let Some(hp)=wall_health(r,f,at) else { return false; };
    // A distracted strike is still an attack, but deals no damage.
    crate::revision52_speed::record_attack(r.player.id);
    if engine::condition(&r.player,"distracted") != 0. {
        r.player.conditions.shift_remove("distracted");
        engine::log(r,"You miss the wall.","player");
        return melee;
    }
    let variance=0.75+crate::rng::random(r)*0.5;
    let damage=crate::combat::ordinary_strike_damage_for_run(r,base*multiplier,variance,0.,false,false);
    let built = r.simulation_revision.value_or(29.);
    let f = r.floor_mut().unwrap();
    let left=hp.saturating_sub(damage as u16);
    if left == 0 {
        if let Some(v)=f.river_wall_hp.as_mut() { v.shift_remove(&at); }
        f.tiles[at]="floor".into();
        crate::ichor::enqueue_opening_revision(f,at,built);
    } else if left != hp {
        f.river_wall_hp.get_or_insert_with(Default::default).insert(at,left);
    }
    if left != hp {
        f.dirty=true;
        crate::events::at(r,"P61","fracture-chip",crate::events::Stage::Impact,&[crate::events::EventPoint{x,y}]);
    }
    if left==0 { engine::log(r,"You break through the wall.","player"); }
    else { engine::log(r,format!("You hit the wall for {damage} damage."),"player"); }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Command;

    fn room() -> Run {
        let mut r:Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision=52.0.into();
        r.river_on_stone_from=0usize.into();
        r.player.abilities=vec![ID.into()];
        r.player.x=10.; r.player.y=10.;
        let f=r.floor_mut().unwrap();
        let w=f.width();
        f.tiles[10*w+10]="floor".into();
        f.tiles[10*w+11]="wall".into();
        r
    }

    #[test]
    fn river_walls_hold_sparse_health_and_break_without_actor_or_loot() {
        let mut r=room();
        let revision=r.simulation_revision.clone();
        let at=10*r.floor().unwrap().width()+11;
        let a=r.player.clone();
        let actor_ids: Vec<_> = r.actors_at(r.depth).iter().map(|a|a.id).collect();
        let inventory=r.inventory.clone();
        assert_eq!(wall_health(&r,r.floor().unwrap(),at),Some(500));
        for _ in 0..100 {
            if wall_health(&r,r.floor().unwrap(),at).is_none() {break;}
            assert!(bump(&mut r,&a,11.,10.));
        }
        assert_eq!(r.floor().unwrap().tiles[at],"floor");
        assert_eq!(wall_health(&r,r.floor().unwrap(),at),None);
        assert_eq!((r.player.x,r.player.y),(10.,10.));
        assert_eq!(r.actors_at(r.depth).iter().map(|a|a.id).collect::<Vec<_>>(),actor_ids);
        assert_eq!(r.inventory,inventory);
        assert_eq!(r.simulation_revision,revision);
    }

    #[test]
    fn river_weapon_projectile_can_hit_a_wall_but_improvised_throw_cannot() {
        let mut r=room();
        // Keep the impact local even on a sparsely authored fixture.
        let at=10*r.floor().unwrap().width()+11;
        let items=[crate::Item{id:9876.,name:"Sword".into(),kind:"weapon".into(),
            damage:60.0.into(),hands:1.0.into(),..Default::default()},
            crate::Item{id:9877.,name:"Ring".into(),kind:"ring".into(),..Default::default()}];
        r.inventory.extend(items);
        assert_eq!(crate::projectiles::command(&mut r,&Command::Throw{id:9876.,x:11.,y:10.}).unwrap(),Some(true));
        let after=wall_health(&r,r.floor().unwrap(),at).unwrap();
        assert!(after<HP,"deliberately aimed weapon reached the wall");
        assert_eq!(crate::projectiles::command(&mut r,&Command::Throw{id:9877.,x:11.,y:10.}).unwrap(),Some(true));
        assert_eq!(wall_health(&r,r.floor().unwrap(),at),Some(after));
    }

    #[test]
    fn river_does_not_change_legacy_walls_or_allow_outside_grid_effects() {
        let mut r=room();
        r.player.x=0.;
        r.player.conditions.insert("confused".into(),10.);
        let before=r.clone();
        let outcome=engine::dispatch(&mut r,&Command::Move{dx:-1.,dy:0.}).unwrap();
        assert!(!outcome.took_turn);
        assert_eq!(r,before);
        r.river_on_stone_from=Field::Null;
        assert!(!owned(&r));
    }
}
