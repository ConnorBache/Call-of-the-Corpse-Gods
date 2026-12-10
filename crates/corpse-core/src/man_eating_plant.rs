//! The grove hazard is an actor for combat, but not an ordinary horde AI.
use crate::{Actor, Run, engine::{self, EngineError}, movement::{self, Point}};
use std::sync::OnceLock;

pub const KIND: &str = "man-eating-plant";
pub const NAME: &str = "Man Eating Plant";
pub const GLYPH: &str = "P";
pub const COLOR: &str = "#58ff32";
pub const APPEARANCE: &str = "A huge man eating plant, complete with teeth, and a sweet smelling saliva.";
pub const HISTORY: &str = "A huge ancestor of the Venus Fly Trap, the Man Eating Plant will eat anything it catches, person or monster.";
const CHOMPER: &str = "pale:Biter";
const TRAITS: [&str; 2] = ["enemy:beast:rooted", "enemy:beast:everburn"];

pub fn is(a: &Actor) -> bool {
    a.creature_kind.as_ref().is_some_and(|kind| kind == KIND)
}

pub(crate) fn create(id: f64, x: f64, y: f64, revision: f64) -> Result<Actor, String> {
    // Use the same current numeric profile as an ordinary Pale Chomper. Do
    // not copy Pale abilities, identity markers, or birth-context effects.
    let chomper = crate::population::create_actor_revision(CHOMPER, id, x, y, false, revision)?;
    let mut plant = Actor {
        id, x, y, hp: chomper.hp, max_hp: chomper.max_hp, stats: chomper.stats,
        energy: chomper.energy, heartless: true.into(), creature_kind: KIND.to_owned().into(),
        name: NAME.into(), glyph: GLYPH.into(), color: COLOR.into(), state: "wandering".into(),
        abilities: TRAITS.into_iter().map(str::to_owned).collect(),
        ..Default::default()
    };
    for key in ["weaponDamage", "weaponOffenseMultiplier"] {
        if let Some(&value) = chomper.conditions.get(key) {
            plant.conditions.insert(key.into(), value);
        }
    }
    Ok(plant)
}

pub(crate) fn definition() -> &'static crate::enemy_traits::Definition {
    static DEF: OnceLock<crate::enemy_traits::Definition> = OnceLock::new();
    DEF.get_or_init(|| crate::enemy_traits::Definition {
        bleeds: Some(false), id: KIND.into(), name: NAME.into(), glyph: GLYPH.into(),
        color: COLOR.into(), abilities: TRAITS.into_iter().map(str::to_owned).collect(),
    })
}

pub(crate) fn ignores_target(r: &Run, a: &Actor, b: &Actor) -> bool {
    a.id != r.player.id && is(b)
}

/// Trigger only at a committed arrival, not when a room is populated, a save
/// is opened, or an adjacent creature waits. Enumeration preserves actor order.
pub(crate) fn react_to_arrival(r: &mut Run, id: f64, old: usize) -> Result<(), EngineError> {
    let Some(a) = engine::actor(r, id) else { return Ok(()); };
    if a.dead.value_or(false) || a.hp <= 0. || is(a) || crate::dreamwalking::inert(r, a)
        || crate::revision50_nightmares::is_decoy(a) || r.status != "playing" { return Ok(()); }
    let Some(f) = r.floor() else { return Ok(()); };
    let w = f.width();
    let (ox, oy) = ((old % w) as f64, (old / w) as f64);
    let (x, y) = (a.x, a.y);
    if (ox, oy) == (x, y) { return Ok(()); }
    let adjacent = |plant: &Actor, x: f64, y: f64| {
        let d = (plant.x - x).abs().max((plant.y - y).abs());
        d > 0. && d <= 1. && movement::diagonal_step_allowed(&f.tiles, w,
            Point { x: plant.x as i32, y: plant.y as i32 }, Point { x: x as i32, y: y as i32 }, false)
    };
    let biters: Vec<_> = r.actors_at(r.depth).iter().filter(|plant|
        is(plant) && !plant.dead.value_or(false) && plant.hp > 0.
        && engine::condition(plant, "paralyzed") <= 0.
        && crate::dreamwalking::same_plane(r, plant, a) && adjacent(plant, x, y)
        && !adjacent(plant, ox, oy))
        .map(|plant| plant.id).collect();
    let depth = r.depth;
    for plant in biters {
        if r.depth != depth || r.status != "playing"
            || !engine::actor(r, id).is_some_and(|a| !a.dead.value_or(false) && a.hp > 0. && (a.x, a.y) == (x, y)) {
            break;
        }
        engine::attack(r, plant, id, 1.)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Field, population::create_actor_revision};

    fn room() -> Run {
        let mut r: Run = serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision = 52.0.into();
        r.phase = "normal".to_owned().into();
        r.player.x = 10.;
        r.player.y = 10.;
        r.player.hp = 1000.;
        r.player.max_hp = 1000.;
        r.player.base_max_hp = 1000.0.into();
        r.player.stats.dodge = -1000.;
        r.player.abilities.clear();
        r.player.active.clear();
        r.player.conditions.clear();
        r.inventory.clear();
        r.actors.values_mut().for_each(|a| *a = Default::default());
        r.ground.values_mut().for_each(|g| *g = Default::default());
        let f = r.floor_mut().unwrap();
        f.tiles.fill("floor".into());
        f.lights.fill(100.);
        f.environment = Field::Missing;
        f.currents = Field::Missing;
        f.doors = Field::Missing;
        f.vents = Field::Missing;
        let mut plant = create_actor_revision(KIND, 800., 12., 10., false, 52.).unwrap();
        plant.stats.accuracy = 10000.;
        r.actors_at_mut(r.depth).push(plant);
        r.next_id = 1000.;
        r
    }

    #[test]
    fn plant_copies_chomper_combat_without_pale_traits_or_heart() {
        let a = create_actor_revision(KIND, 800., 10., 10., true, 52.).unwrap();
        let b = create_actor_revision(CHOMPER, 801., 10., 10., false, 52.).unwrap();
        assert_eq!((a.hp, a.max_hp, a.stats.offense, a.stats.accuracy, a.stats.dodge, a.stats.dr),
            (b.hp, b.max_hp, b.stats.offense, b.stats.accuracy, b.stats.dodge, b.stats.dr));
        assert_eq!(a.name, NAME);
        assert!(a.heartless.value_or(false));
        assert_eq!(a.abilities, TRAITS.into_iter().map(str::to_owned).collect::<Vec<_>>());
        assert!(create_actor_revision(KIND, 800., 10., 10., false, 51.).is_err());

        let mut r = room();
        engine::damage_environment(&mut r, 800., 500., None, "acid", true).unwrap();
        assert!(engine::actor(&r, 800.).unwrap().dead.value_or(false));
        assert!(r.ground.values().all(|g|g.is_empty()));
    }

    #[test]
    fn bites_on_entry_not_while_waiting_or_moving_within_reach() {
        let mut r = room();
        let id = r.player.id;
        assert_eq!(r.player.hp, 1000.);
        assert!(engine::move_actor(&mut r, id, 1., 0., false).unwrap());
        let hp = r.player.hp;
        assert!(hp < 1000.);
        engine::monster_ai_turn(&mut r, 800., false).unwrap();
        assert_eq!(r.player.hp, hp);
        assert!(engine::move_actor(&mut r, id, 0., 1., false).unwrap());
        assert_eq!(r.player.hp, hp);
        assert!(engine::move_actor(&mut r, id, -1., 0., false).unwrap());
        assert!(engine::move_actor(&mut r, id, 1., 0., false).unwrap());
        assert!(r.player.hp < hp);
    }

    #[test]
    fn bites_monsters_on_entry_without_aggro_and_cannot_move() {
        for state in ["hunting", "ally"] {
            let mut r = room();
            let mut rat = create_actor_revision("rat", 801., 14., 10., false, 52.).unwrap();
            rat.state = state.into();
            rat.stats.dodge = -1000.;
            let rat_hp = rat.hp;
            let plant_hp = engine::actor(&r, 800.).unwrap().hp;
            r.actors_at_mut(r.depth).push(rat);
            assert!(engine::move_actor(&mut r, 801., -1., 0., false).unwrap());
            assert!(engine::actor(&r, 801.).unwrap().hp < rat_hp);
            if state == "ally" {
                assert!(crate::ai::nearest_ally_enemy(&r, engine::actor(&r, 801.).unwrap()).is_none());
            }
            engine::attack(&mut r, 801., 800., 1.).unwrap();
            assert!(!engine::move_actor(&mut r, 801., -1., 0., false).unwrap());
            assert!(!engine::move_actor(&mut r, 800., 0., 1., false).unwrap());
            assert_eq!(engine::actor(&r, 800.).unwrap().hp, plant_hp);
        }
    }

    #[test]
    fn plant_does_not_start_burning_but_ignition_does_not_expire() {
        let mut r = room();
        let hp = engine::actor(&r, 800.).unwrap().hp;
        crate::environment::tick_environment(&mut r).unwrap();
        assert_eq!(engine::condition(engine::actor(&r, 800.).unwrap(), "burning"), 0.);
        assert!(crate::corpses::apply_burning_run(&mut r, 800., 52., 0.5, None, None, None) > 0.);
        for _ in 0..25 { crate::environment::tick_environment(&mut r).unwrap(); }
        assert!(engine::condition(engine::actor(&r, 800.).unwrap(), "burning") > 0.);
        assert_eq!(engine::actor(&r, 800.).unwrap().hp, hp);
    }
}
