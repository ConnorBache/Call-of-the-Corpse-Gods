//! One-shot Rooms First floor traps. A trap overlays ordinary floor, so an
//! obstruction, chasm, or temporary flood cannot activate the covered plate.
use crate::{Floor, Item, Run, engine::{self, EngineError}};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Trap { Incineration, Everdark, DeathGas }

impl Trap {
    pub fn from_terrain(terrain: &str) -> Option<Self> {
        Some(match terrain {
            "incineration trap" => Self::Incineration,
            "everdark trap" => Self::Everdark,
            "death gas trap" => Self::DeathGas,
            _ => return None,
        })
    }

    pub fn terrain(self) -> &'static str {
        match self {
            Self::Incineration => "incineration trap",
            Self::Everdark => "everdark trap",
            Self::DeathGas => "death gas trap",
        }
    }
}

/// O(1) lookup of the present, uncovered, armed trap. Both navigation and
/// committed arrivals read the same authoritative floor overlay.
pub fn armed_at(f: &Floor, at: usize) -> Option<Trap> {
    if f.tiles.get(at).map(String::as_str) != Some("floor") { return None; }
    Trap::from_terrain(f.rooms_first_terrain.as_ref()?.get(at)?)
}

fn discharge(r: &mut Run, at: usize, source: Option<f64>) -> Result<(), EngineError> {
    if !r.rooms_first_shifting_pits_birth.value_or(false) || crate::dreamwalking::context_dream(r) {
        return Ok(());
    }
    let Some(trap) = r.floor().and_then(|f| armed_at(f, at)) else { return Ok(()); };
    let f = r.floor_mut().unwrap();
    let w = f.width();
    // Native trap placement only overlays contorted flesh and otherworldly
    // stone; substrate survives the overlay and distinguishes the two.
    let old_floor = if f.substrates.as_ref().and_then(|s| s.get(at)).map(String::as_str) == Some("earth") {
        "contorted flesh"
    } else {
        "otherworldly stone"
    };
    f.rooms_first_terrain.as_mut().unwrap()[at] = old_floor.into();
    f.dirty = true;
    let (x, y) = (at % w, at / w);
    if r.player.hp > 0. && !r.player.dead.value_or(false) && !crate::dreamwalking::active(r)
        && crate::vision::directly_visible_tile(r, x, y) {
        let mut name = trap.terrain().to_owned();
        name[..1].make_ascii_uppercase();
        engine::log(r, format!("{name} triggers."), "environment");
    }
    match trap {
        Trap::Incineration => {
            let wave = crate::potion_animation::begin(r, "incineration", x as f64, y as f64, None);
            crate::revision50_potions::incinerate_from(r, x as f64, y as f64, 1., source)?;
            if let Some(action) = wave { crate::events::checkpoint_for_action(r, action); }
        }
        Trap::Everdark | Trap::DeathGas => {
            let gas = if trap == Trap::Everdark { crate::environment::EVERDARK } else { crate::death_gas_rules::GAS };
            let owner = crate::environment::source_id(r, source);
            crate::environment::add_gas(r.floor_mut().unwrap(), at, gas, 100., owner).map_err(EngineError)?;
        }
    }
    Ok(())
}

/// Committed walking or body displacement, never a move preview. Airborne
/// bodies, decoys, and the other plane don't press the physical plate.
pub(crate) fn actor_arrival(r: &mut Run, id: f64, old: usize) -> Result<(), EngineError> {
    let Some(a) = engine::actor(r, id) else { return Ok(()); };
    let Some(f) = r.floor() else { return Ok(()); };
    let Some(at) = crate::portals::cell(f, a.x, a.y) else { return Ok(()); };
    if at == old || armed_at(f, at).is_none() || a.dead.value_or(false) || a.hp <= 0.
        || !crate::dreamwalking::contact_plane(r, a) || crate::travel::flying(r, a)
        || crate::revision50_nightmares::is_decoy(a) {
        return Ok(());
    }
    discharge(r, at, None)
}

/// Use actual traced impact (after walls, intervening bodies and portals),
/// not the aimed coordinate. Normal bottle and bow execution never trip it.
pub(crate) fn item_impact(r: &mut Run, item: &Item, x: f64, y: f64) -> Result<(), EngineError> {
    if item.kind == "potion" { return Ok(()); }
    if let Some(at) = r.floor().and_then(|f| crate::portals::cell(f, x, y)) {
        let player=r.player.id;
        discharge(r, at, Some(player))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Command, Field};

    fn room(trap: Trap) -> (Run, usize) {
        let mut r: Run = serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision=52.0.into();
        r.rooms_first_shifting_pits_birth=true.into();
        r.potion_rules_from=0usize.into();
        r.actors=Default::default();
        r.ground.clear();
        r.inventory.clear();
        r.player.x=10.;r.player.y=10.;
        r.player.active.clear();r.player.abilities.clear();r.player.conditions.clear();
        let f=r.floor_mut().unwrap();
        let at=10*f.width()+12;
        f.tiles.fill("floor".into());
        f.doors=Field::Missing;
        f.environment=Field::Missing;
        f.portals=Field::Missing;
        f.non_euclidean=Field::Missing;
        f.speed_up=Field::Missing;
        f.grates=Field::Missing;
        f.permanent_fire=Field::Missing;
        f.rooms_first_terrain=vec!["otherworldly stone".into();f.tiles.len()].into();
        f.rooms_first_terrain.as_mut().unwrap()[at]=trap.terrain().into();
        (r,at)
    }

    fn throw(r:&mut Run,id:f64,x:f64) {
        assert_eq!(crate::projectiles::command(r,&Command::Throw{id,x,y:10.}).unwrap(),Some(true));
    }

    #[test]
    fn thrown_non_potion_matches_the_same_incineration_impact() {
        let (mut r,at)=room(Trap::Incineration);
        let mut potion=r.clone();
        r.inventory.push(Item{id:800.,kind:"ring".into(),name:"Plain ring".into(),..Item::default()});
        potion.inventory.push(Item{id:801.,kind:"potion".into(),name:"Potion of Incineration".into(),
            effect:"incineration".to_owned().into(),..Item::default()});
        throw(&mut r,800.,12.);
        throw(&mut potion,801.,12.);
        let normal=r.floor().unwrap();
        assert!(armed_at(normal,at).is_none());
        assert_eq!(armed_at(potion.floor().unwrap(),at),Some(Trap::Incineration));
        assert_eq!(normal.environment,potion.floor().unwrap().environment);
        let fire=&normal.environment.as_ref().unwrap().fire;
        assert_eq!(fire.iter().filter(|&&v|v>0.).count(),13);
        assert_eq!(r.player.conditions,potion.player.conditions);
        assert!(r.ground.get(&r.depth.to_string()).unwrap().iter().any(|g|g.item.id==800.));
        assert_eq!(r.rng,potion.rng);
    }

    #[test]
    fn exact_landing_only_discharges_overlaid_gas_once_and_legacy_ignores_it() {
        for (trap,gas) in [(Trap::Everdark,crate::environment::EVERDARK), (Trap::DeathGas,crate::death_gas_rules::GAS)] {
            let (mut r,at)=room(trap);
            let mut legacy=r.clone();
            legacy.rooms_first_shifting_pits_birth=Field::Missing;
            legacy.inventory.push(Item{id:799.,kind:"ring".into(),name:"Plain ring".into(),..Item::default()});
            throw(&mut legacy,799.,12.);
            assert_eq!(armed_at(legacy.floor().unwrap(),at),Some(trap));
            r.inventory.push(Item{id:800.,kind:"ring".into(),name:"Plain ring".into(),..Item::default()});
            // Passing over the plate does not trip it.
            throw(&mut r,800.,13.);
            assert_eq!(armed_at(r.floor().unwrap(),at),Some(trap));
            r.floor_mut().unwrap().tiles[at-1]="wall".into();
            r.inventory.push(Item{id:802.,kind:"ring".into(),name:"Plain ring".into(),..Item::default()});
            throw(&mut r,802.,12.);
            assert_eq!(armed_at(r.floor().unwrap(),at),Some(trap));
            r.floor_mut().unwrap().tiles[at-1]="floor".into();
            r.inventory.push(Item{id:803.,kind:"ring".into(),name:"Plain ring".into(),..Item::default()});
            throw(&mut r,803.,12.);
            let f=r.floor().unwrap();
            assert_eq!(f.tiles[at],"floor");
            assert!(armed_at(f,at).is_none());
            assert_eq!(crate::environment::gas_kind_at(f.environment.as_ref().unwrap(),at),Some(gas));
            let snapshot=r.clone();
            item_impact(&mut r,&Item{kind:"ring".into(),..Default::default()},12.,10.).unwrap();
            assert_eq!(r,snapshot);
        }
    }

    #[test]
    fn trap_pathing_goes_around_an_armed_tile_when_the_detour_is_open() {
        let (mut r,at)=room(Trap::DeathGas);
        let depth=r.depth;
        let rat=crate::population::create_actor_revision("rat",800.,11.,10.,false,52.).unwrap();
        r.actors_at_mut(depth).push(rat);
        let goal=crate::movement::Point{x:14,y:10};
        for _ in 0..8 {
            let a=engine::actor(&r,800.).unwrap();
            if (a.x,a.y)==(14.,10.) { break; }
            let step=engine::creature_path_step(&mut r,800.,goal).expect("alternate route");
            assert!(engine::move_actor(&mut r,800.,step.x as f64,step.y as f64,true).unwrap());
        }
        let a=engine::actor(&r,800.).unwrap();
        assert_eq!((a.x,a.y),(14.,10.));
        assert_eq!(armed_at(r.floor().unwrap(),at),Some(Trap::DeathGas));
    }

    #[test]
    fn ground_arrival_uses_same_armed_plate_for_player_and_monster_but_flight_exempts() {
        let (mut r,at)=room(Trap::DeathGas);
        let id=r.player.id;
        r.player.x=11.;
        r.player.conditions.insert("flying".into(),5.);
        assert!(engine::move_actor(&mut r,id,1.,0.,true).unwrap());
        assert_eq!(r.player.x,12.);
        assert_eq!(armed_at(r.floor().unwrap(),at),Some(Trap::DeathGas));
        assert!(engine::move_actor(&mut r,id,-1.,0.,true).unwrap());

        let mut ordinary=r.clone();
        ordinary.player.conditions.shift_remove("flying");
        assert!(engine::move_actor(&mut ordinary,id,1.,0.,true).unwrap());
        assert!(armed_at(ordinary.floor().unwrap(),at).is_none());

        r.player.x=10.;
        let depth=r.depth;
        let a=crate::population::create_actor_revision("rat",800.,11.,10.,false,52.).unwrap();
        r.actors_at_mut(depth).push(a);
        engine::actor_mut_trusted(&mut r,800.).unwrap().conditions.insert("forcedMove".into(),1.);
        assert!(engine::move_actor(&mut r,800.,1.,0.,true).unwrap());
        let f=r.floor().unwrap();
        assert!(armed_at(f,at).is_none());
        let gas=f.environment.as_ref().unwrap();
        assert_eq!(crate::environment::gas_kind_at(gas,at),Some(crate::death_gas_rules::GAS));
        assert_eq!(gas.gas_owner.as_ref().unwrap()[at],-1.);
    }
}

/// Same route cost as other environmental hazards. Airborne creatures
/// never press the plate, and wrong-plane map projections do not expose it.
pub(crate) fn creature_hazard_at(r:&Run,a:&crate::Actor,at:usize)->bool {
    (r.rooms_first_shifting_pits_birth.value_or(false) && !crate::dreamwalking::context_dream(r)
        && !crate::travel::flying(r,a)
        && r.floor().is_some_and(|f|armed_at(f,at).is_some()))
        || crate::environment::creature_hazard_at(r,a,at)
}
