//! Bombardier's ignition-before-damage radius-five blast, current trait and legacy casts.
use crate::{
    Run,
    engine::{self, actor, actor_mut_trusted, condition},
};
pub const DETONATE_COOLDOWN: u8 = 50;
pub const DETONATE_READY: &str = "bombardierDetonateReadyAt";

pub fn cooldown_enabled(r: &Run) -> bool {
    crate::monster_spells::long_enemy_casts(r)
        && r.bombardier_cooldown_birth == crate::Field::Value(true)
}

pub fn reactive_enabled(r: &Run) -> bool {
    r.simulation_revision.value_or(29.) >= 52. && r.bombardier_retaliation_from.as_ref().is_some()
}

/// Run after the triggering packet (including death) has been resolved. The
/// retained endpoint supplies the position and attribution even on a lethal hit.
pub(crate) fn after_damage(r: &mut Run, beetle: &crate::Actor, actual_hp_damage: f64) -> Result<(), String> {
    if actual_hp_damage <= 0. || !reactive_enabled(r)
        || !crate::enemy_traits::has_enemy_ability(beetle, "enemy:beast:detonate")
    {
        return Ok(());
    }
    let state = engine::actor_any(r, beetle.id).unwrap_or(beetle);
    if r.tick < condition(state, DETONATE_READY) {
        return Ok(());
    }
    // Reserve before ignition. Nested blasts can chain into another beetle,
    // but cannot trigger the same beetle again while this one is resolving.
    let ready = r.tick + f64::from(DETONATE_COOLDOWN);
    if let Some(a) = actor_mut_trusted(r, beetle.id) {
        a.conditions.insert(DETONATE_READY.into(), ready);
    }
    let _action = crate::events::action_scope(r);
    let action = crate::events::current_action();
    if crate::events::actor_observed(r, beetle) {
        let name = crate::actor_presentation::name(r, beetle).to_owned();
        engine::log(r, format!("{name} empties its reservoirs in an enormous explosion!"), "enemy");
    }
    crate::environment::explode_with_source_snapshot(
        r, beetle.x, beetle.y,
        crate::environment::ExplosionOptions {
            radius: 5., source: Some(beetle.id), direct_impact: true,
            ignite_first: true, reactive_reservoir: true, ..Default::default()
        },
        None, beetle,
    )?;
    crate::events::checkpoint_for_action(r, action);
    Ok(())
}

pub fn special_action(r: &mut Run, id: f64, target: f64) -> Result<bool, String> {
    if reactive_enabled(r) { return Ok(false); }
    let a = actor(r, id).ok_or("Bombardier actor missing")?.clone();
    let b = actor(r, target).ok_or("Bombardier target missing")?.clone();
    let timed = cooldown_enabled(r);
    if !a.abilities.iter().any(|s| s == "enemy:beast:detonate")
        || (a.x - b.x).hypot(a.y - b.y) > 5.0
        || (timed && (r.tick < condition(&a, DETONATE_READY)
            || crate::abilities::unspeak_blocks_cooldowns(r, &a)))
        || (!crate::enemy_energy::has_no_pool(r, &a) && a.energy <= 0.0)
        || !engine::enemy_spend(r, id, a.energy)
    {
        return Ok(false);
    }
    if timed {
        let ready = r.tick + f64::from(DETONATE_COOLDOWN);
        actor_mut_trusted(r, id).unwrap().conditions.insert(DETONATE_READY.into(), ready);
    }
    crate::environment::explode(
        r,
        a.x,
        a.y,
        crate::environment::ExplosionOptions {
            radius: 5.0,
            source: Some(id),
            direct_impact: true,
            ignite_first: true,
            ..Default::default()
        },
        None,
    )?;
    let a = actor(r, id).unwrap_or(&a).clone();
    let b = actor(r, target).unwrap_or(&b).clone();
    crate::monster_horn::report(
        r,
        &a,
        &b,
        "empties its reservoirs in an enormous explosion!",
    );
    Ok(true)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn retaliation_room() -> (Run, f64) {
        let mut r = crate::startup::create_avatar_run("0-5-11:bombardier-retaliation").unwrap();
        assert!(reactive_enabled(&r));
        r.tick = 100.;
        r.player.x = 11.;
        r.player.y = 10.;
        r.player.max_hp = 1000.;
        r.player.base_max_hp = 1000.0.into();
        r.player.hp = 1000.;
        r.player.abilities.clear();
        r.player.active.clear();
        r.player.conditions.clear();
        r.player.stats.perception = 300.;
        let f = r.floor_mut().unwrap();
        f.tiles.fill("floor".into());
        f.lights.fill(100.);
        f.portals = crate::Field::Missing;
        f.non_euclidean = crate::Field::Missing;
        f.doors = crate::Field::Missing;
        let id = r.next_id;
        r.next_id += 1.;
        let mut beetle = crate::population::create_actor_revision("bombardier", id, 10., 10., false, 52.).unwrap();
        beetle.hp = 500.;
        beetle.max_hp = 500.;
        beetle.energy = 0.;
        beetle.state = "hunting".into();
        *r.actors_at_mut(r.depth) = vec![beetle];
        (r, id)
    }

    #[test]
    fn passive_is_only_armed_by_lost_hp_then_rearms_at_exact_turn() {
        let (mut r, id) = retaliation_room();
        let player = r.player.id;
        assert!(!crate::ai::enemy_action(&mut r, id, player).unwrap());
        assert_eq!(r.player.hp, 1000.);
        engine::damage_environment(&mut r, id, 0., None, "poison", true).unwrap();
        assert_eq!(condition(actor(&r, id).unwrap(), DETONATE_READY), 0.);

        let beetle = actor_mut_trusted(&mut r, id).unwrap();
        beetle.conditions.insert("silenced".into(), 10.);
        beetle.conditions.insert("monsterSurprisedThrough".into(), 100.);
        crate::events::begin();
        engine::damage_environment(&mut r, id, 1., None, "poison", true).unwrap();
        let events = crate::events::finish();
        let nova: Vec<_> = events.iter().filter(|e|e.animation.as_ref().is_some_and(|a|a.style=="nova-bombardier")).collect();
        assert_eq!(nova.len(), 1);
        assert_eq!((nova[0].to.x, nova[0].to.y), (10., 10.));
        assert_eq!(nova[0].animation.as_ref().unwrap().proposal, "E37");
        assert_eq!(r.player.hp, 500.);
        assert_eq!(actor(&r, id).unwrap().energy, 0.);
        assert_eq!(condition(actor(&r, id).unwrap(), DETONATE_READY), 150.);

        r.player.hp = 1000.;
        r.tick = 149.;
        engine::damage_environment(&mut r, id, 1., None, "poison", true).unwrap();
        assert_eq!(r.player.hp, 1000.);
        r.tick = 150.;
        assert!(!special_action(&mut r, id, player).unwrap());
        engine::damage_environment(&mut r, id, 1., None, "poison", true).unwrap();
        assert_eq!(r.player.hp, 500.);
        assert_eq!(condition(actor(&r, id).unwrap(), DETONATE_READY), 200.);
    }

    #[test]
    fn lethal_damage_still_bursts_and_wall_keeps_original_blast_cover() {
        for shielded in [false,true] {
            let (mut r, id) = retaliation_room();
            let player = r.player.id;
            if shielded {
                r.player.x = 12.;
                let f = r.floor_mut().unwrap();
                let w = f.width();
                f.tiles[10*w+11] = "wall".into();
            }
            engine::damage_direct(&mut r, id, 900., player, "lightning", true).unwrap();
            assert!(actor(&r, id).is_none_or(|a|a.dead.value_or(false)));
            assert_eq!(r.player.hp, if shielded {1000.} else {500.});
        }
    }

    #[test]
    fn bombardier_matches_frozen_reference() {
        let cases: serde_json::Value =
            serde_json::from_str(include_str!("../../../fixtures/bombardier-v48.json")).unwrap();
        for c in cases.as_array().unwrap() {
            let mut r: Run = serde_json::from_value(c["initial"].clone()).unwrap();
            crate::events::begin();
            let p = r.player.id;
            let result = if c["operation"] == "offscreen" {
                crate::offscreen::tick_inactive_floors(&mut r).unwrap();
                true
            } else {
                special_action(&mut r, 10.0, p).unwrap()
            };
            assert_eq!(result, c["result"].as_bool().unwrap(), "{}", c["kind"]);
            let actual = serde_json::to_value(r).unwrap();
            if !crate::storage::canonical_equal(&actual, &c["expected"]) {
                std::fs::write(
                    "/tmp/bombardier-native.json",
                    serde_json::to_vec(&actual).unwrap(),
                )
                .unwrap();
                std::fs::write(
                    "/tmp/bombardier-source.json",
                    serde_json::to_vec(&c["expected"]).unwrap(),
                )
                .unwrap();
                panic!("{}", c["kind"]);
            }
            assert!(
                crate::storage::canonical_equal(
                    &serde_json::to_value(crate::events::finish()).unwrap(),
                    &c["events"]
                ),
                "{} events",
                c["kind"]
            );
        }
    }
}
