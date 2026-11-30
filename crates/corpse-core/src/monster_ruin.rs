//! Ruin Pulse snapshots endpoint order; every physical body takes its own packet.
use crate::{
    Actor, Run,
    engine::{self, actor, actor_mut_trusted, condition},
};
pub fn ruin_damage(a: &Actor) -> f64 {
    const QUALITIES: [&str; 10] = [
        "infant",
        "child",
        "lesser",
        "unqualified",
        "mature",
        "greater",
        "hulking",
        "ancient",
        "timeless",
        "transcendent",
    ];
    a.zillennia_quality
        .as_ref()
        .and_then(|q| QUALITIES.iter().position(|x| *x == q))
        .map(|i| 28.0 + 8.0 * i as f64)
        .unwrap_or_else(|| 20.0 + a.conditions.get("godbeastDepth").copied().unwrap_or(1.0) * 2.0)
}
/// Revision42 early Zillennia pulse trial. O(1) fixed quality dispatch; no RNG,
/// geometry, cooldown or energy changes. Raw packet is halved here ONCE; existing
/// attack-channel tuning still applies afterward through R51, yielding7/9.
/// Current R52 authors7/9 directly and applies no final attack multiplier.
pub fn ruin_damage_revision(a: &Actor, revision: f64) -> f64 {
    if crate::combat::raw_attack_damage_enabled(revision) {
        return match a.zillennia_quality.as_ref().map(String::as_str) {
            Some("infant") => 7.0,
            Some("child") => 9.0,
            _ => a.zillennia_quality.as_ref().and_then(|q| ["infant", "child", "lesser", "unqualified", "mature", "greater", "hulking", "ancient", "timeless", "transcendent"].iter().position(|x| *x == q))
                .map(|i| 14.0 + 4.0 * i as f64)
                .unwrap_or_else(|| 10.0 + a.conditions.get("godbeastDepth").copied().unwrap_or(1.0)),
        };
    }
    if matches!(revision, 42.0 | 43.0 | 44.0 | 45.0 | 46.0 | 50.0 | 51.0 | 52.0) {
        match a.zillennia_quality.as_ref().map(String::as_str) {
            Some("infant") => return 14.0,
            Some("child") => return 18.0,
            _ => {}
        }
    }
    ruin_damage(a)
}
pub const TIMED_RUIN_COOLDOWN: u8 = 10;
pub const TIMED_RUIN_NEGATED: f64 = 5.;
pub const NEGATED_UNTIL: &str = "ruinNegatedUntil";
const TIMED_RUIN_READY: &str = "childRuinReadyAt";

pub fn child_ruin_enabled(r: &Run) -> bool {
    crate::enemy_traits::gasser_cooldown_enabled(r) && r.child_ruin_birth == crate::Field::Value(true)
}
pub fn all_ruin_enabled(r: &Run) -> bool {
    crate::enemy_traits::birther_twins_enabled(r) && r.zillennia_ruin_birth == crate::Field::Value(true)
}
pub fn timed_ruin(r: &Run, a: &Actor) -> bool {
    if all_ruin_enabled(r) {
        a.zillennia_quality.as_ref().is_some() || a.creature_kind.as_ref().is_some_and(|k| k == "zillennia")
    } else {
        child_ruin_enabled(r) && a.zillennia_quality.as_ref().is_some_and(|q| q == "child")
    }
}
pub fn negated_turns(r: &Run, a: &Actor) -> f64 {
    (condition(a, NEGATED_UNTIL) - r.tick).max(0.)
}
pub fn ruin_cooldown_remaining(r: &Run, a: &Actor) -> f64 {
    if timed_ruin(r, a) {
        (condition(a, TIMED_RUIN_READY) - r.tick).max(0.)
    } else {
        condition(a, "beastCooldown")
    }
}

/// The pulse inflicts the status through armor, but still respects the same
/// protected bodies, planes and spell-interaction gates as the damage packet.
fn negate_hit(r: &mut Run, source: &Actor, target: f64) {
    let Some(a) = actor(r, target) else { return };
    if a.dead.value_or(false) || a.hp <= 0.
        || (target == r.player.id && crate::engine::surprise_response_blocked(r, source))
        || crate::revision50_terrain::is_soldier(a)
        || crate::ahvamitt::is_actor(a)
        || a.abilities.iter().any(|id| id == "enemy:beast:sphinx")
        || !crate::dreamwalking::same_plane(r, source, a)
        || crate::revision50_combat::oblivious_blocks(r, a, Some(source))
        || crate::revision50::duel_blocks(r, source, a)
    {
        return;
    }
    let until = r.tick + crate::monster_statuses::status_duration(r, a, TIMED_RUIN_NEGATED);
    let until = until.max(condition(a, NEGATED_UNTIL));
    if let Some(a) = actor_mut_trusted(r, target) {
        a.conditions.insert(NEGATED_UNTIL.into(), until);
    }
}

pub fn special_action(r: &mut Run, id: f64, target: f64) -> Result<bool, String> {
    let a = actor(r, id).ok_or("Ruin caster missing")?.clone();
    let b = actor(r, target).ok_or("Ruin target missing")?.clone();
    if !a.abilities.iter().any(|s| s == "enemy:beast:ruin-pulse")
        || crate::portals::actor_distance(r, &a, &b) > 3.0
        || ruin_cooldown_remaining(r, &a) != 0.0
        || crate::abilities::unspeak_blocks_cooldowns(r, &a)
        || !crate::monster_horn::spell_spend(r, id, 20.0)
    {
        return Ok(false);
    }
    // Presentation reuses the exact point-distance and LOS admission rules.
    // O(N*(portal distance+LOS)) on a successful cast, no RNG or geometry writes.
    crate::animation_enemy::wave(r,&a,"E51",false,Some(3.),true,false);
        let wave_action=crate::events::current_action();
    let timed = timed_ruin(r, &a);
    // O(A * (A + LOS + damage)), stable source array snapshot, no target RNG.
    let ids: Vec<f64> = std::iter::once(&r.player)
        .chain(r.actors_at(r.depth))
        .map(|v| v.id)
        .collect();
    for victim in ids {
        let a = if crate::revision50::enabled(r) {a.clone()}
            else {engine::actor_any(r, id).unwrap_or(&a).clone()};
        let pulse = ruin_damage_revision(&a, r.simulation_revision.value_or(29.0));
        if let Some(v) = actor(r, victim).cloned() {
            if victim != id
                && !v.dead.value_or(false)
                && crate::portals::actor_distance(r, &a, &v) <= 3.0
                && crate::vision::line_of_sight(r, &a, &v)
            {
                // Range and LOS have resolved this fresh ability activation impact.
                // This is not a periodic aura/environment callback; a retained
                // player source may earn Reaping, an allied caster may not.
                if crate::dreamwalking::same_plane(r, &a, &v)
                    && crate::revision50_nightmares::strike(r, victim) { continue; }
                let packets=crate::events::damage_count(victim);
                engine::damage_direct_with_source_snapshot(
                    r,
                    victim,
                    pulse,
                    &a,
                    "attack",
                    false,
                )
                .map_err(|e| e.0)?;
                if timed { negate_hit(r, &a, victim); }
                if crate::events::damage_count(victim)>packets {
                    crate::animation_enemy::mark(r,&v,"E51","puncture-violet",crate::events::Stage::Health);
                }
            }
        }
    }
    let ready_at = r.tick + f64::from(TIMED_RUIN_COOLDOWN);
    if let Some(a) = actor_mut_trusted(r, id) {
        if timed { a.conditions.insert(TIMED_RUIN_READY.into(), ready_at); }
        else { a.conditions.insert("beastCooldown".into(), 3.0); }
    }
    let a = actor(r, id).unwrap_or(&a).clone();
    if !crate::events::enabled(r) {crate::events::actor_event(r, &a, "burst", "Ruin pulse", None, None);}
    let b = actor(r, target).unwrap_or(&b);
    let b = b.clone();
    crate::monster_horn::report(r, &a, &b, "unleashes a pulse of ruin.");
    crate::events::checkpoint_for_action(r,wave_action);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn child_ruin_negates_both_sides_and_uses_ten_normal_turns() {
        let mut r: Run = serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision = 52.0.into();
        r.apollyon_route_birth = true.into();
        r.enemy_energy_v1 = true.into();
        r.hemomancer_split_birth = true.into();
        r.gasser_cooldown_birth = true.into();
        r.child_ruin_birth = true.into();
        r.combat_pack_rules_from = 0usize.into();
        r.player.x = 12.;
        r.player.y = 10.;
        r.player.hp = 110.;
        r.player.max_hp = 110.;
        r.player.conditions.clear();
        r.player.abilities = vec!["lichor-blood-letting".into()];
        r.inventory.clear();
        r.offers.clear();
        let f = r.floor_mut().unwrap();
        f.tiles.fill("floor".into());
        f.lights.fill(100.);
        f.doors = crate::Field::Missing;
        f.portals = crate::Field::Missing;
        f.non_euclidean = crate::Field::Missing;
        let d = r.depth;
        r.actors_at_mut(d).clear();
        let mut z = crate::population::zillennia_revision(5, 52.).unwrap();
        z.id = 900.; z.x = 10.; z.y = 10.;
        // Isolate the timed effect from its independent Mouth of Silence.
        z.abilities.retain(|s| s != "enemy:beast:silence-aura");
        z.energy = 120.;
        r.actors_at_mut(d).push(z);
        for (id, x, y) in [(901., 10., 12.), (902., 10., 14.)] {
            let mut ally = crate::population::create_actor_revision("dryad", id, x, y, false, 52.).unwrap();
            ally.state = "hunting".into();
            r.actors_at_mut(d).push(ally);
        }
        let t = r.tick;
        let p = r.player.id;
        let mut all = r.clone();
        all.pale_spitter_plain_birth = true.into();
        all.screamer_twenty_birth = true.into();
        all.birther_twins_birth = true.into();
        all.zillennia_ruin_birth = true.into();
        for template_depth in (1..=40).step_by(4) {
            let mut legacy_form = r.clone();
            let mut new_form = all.clone();
            let mut z = crate::population::zillennia_revision(template_depth, 52.).unwrap();
            z.id = 900.; z.x = 10.; z.y = 10.;
            z.energy = 120.;
            z.abilities.retain(|s| s != "enemy:beast:silence-aura");
            let quality = z.zillennia_quality.as_ref().unwrap().clone();
            *actor_mut_trusted(&mut legacy_form, 900.).unwrap() = z.clone();
            *actor_mut_trusted(&mut new_form, 900.).unwrap() = z;
            assert!(special_action(&mut legacy_form, 900., p).unwrap());
            assert!(special_action(&mut new_form, 900., p).unwrap());
            let after = actor(&new_form, 900.).unwrap();
            assert_eq!(new_form.player.hp, legacy_form.player.hp, "{quality}");
            assert_eq!(after.energy, 100., "{quality}");
            assert_eq!(ruin_cooldown_remaining(&new_form, after), 10., "{quality}");
            assert_eq!(negated_turns(&new_form, &new_form.player), 5., "{quality}");
            if quality != "child" {
                assert_eq!(ruin_cooldown_remaining(&legacy_form, actor(&legacy_form, 900.).unwrap()), 3., "{quality}");
                assert_eq!(negated_turns(&legacy_form, &legacy_form.player), 0., "{quality}");
            }
        }
        let mut legacy = r.clone();
        legacy.child_ruin_birth = crate::Field::Missing;
        assert!(special_action(&mut legacy, 900., p).unwrap());
        assert_eq!(ruin_cooldown_remaining(&legacy, actor(&legacy, 900.).unwrap()), 3.);
        assert_eq!(negated_turns(&legacy, &legacy.player), 0.);

        assert!(special_action(&mut r, 900., p).unwrap());
        assert_eq!(r.player.hp, legacy.player.hp);
        assert_eq!(actor(&r, 900.).unwrap().energy, 100.);
        assert_eq!(ruin_cooldown_remaining(&r, actor(&r, 900.).unwrap()), 10.);
        assert_eq!(negated_turns(&r, &r.player), 5.);
        assert_eq!(negated_turns(&r, actor(&r, 900.).unwrap()), 0.);
        assert_eq!(negated_turns(&r, actor(&r, 901.).unwrap()), 5.);
        assert_eq!(negated_turns(&r, actor(&r, 902.).unwrap()), 0.);
        assert!(!crate::monster_horn::spell_spend(&mut r, 901., 5.));
        let action = crate::Command::Ability{id:"lichor-blood-letting".into(),target:crate::Field::Missing,x:crate::Field::Missing,y:crate::Field::Missing};
        assert!(!engine::dispatch(&mut r, &action).unwrap().took_turn);
        assert_eq!(r.tick, t);
        r.tick = t + 4.;
        assert!(crate::abilities::ability_negated(&r, &r.player));
        r.tick = t + 5.;
        assert!(!crate::abilities::ability_negated(&r, &r.player));
        r.tick = t + 9.;
        assert!(!special_action(&mut r, 900., p).unwrap());
        r.tick = t + 10.;
        assert!(special_action(&mut r, 900., p).unwrap());

        let mut other = legacy;
        other.child_ruin_birth = true.into();
        let a = actor_mut_trusted(&mut other, 900.).unwrap();
        a.zillennia_quality = "lesser".to_string().into();
        a.conditions.shift_remove("beastCooldown");
        assert!(special_action(&mut other, 900., p).unwrap());
        assert_eq!(ruin_cooldown_remaining(&other, actor(&other, 900.).unwrap()), 3.);
        assert_eq!(negated_turns(&other, &other.player), 0.);
    }

    #[test]
    fn revision42_early_pulse_is_local_and_once_scaled() {
        let mut actor=Actor::default();
        for (quality,old,new) in [("infant",28.,14.),("child",36.,18.),("lesser",44.,44.)] {
            actor.zillennia_quality=quality.to_string().into();
            for rev in [29.,30.,31.,32.,33.,34.,35.,36.,37.,38.,39.,40.,41.] {
                assert_eq!(ruin_damage_revision(&actor,rev),old);
            }
            assert_eq!(ruin_damage_revision(&actor,42.),new);
            assert_eq!(crate::combat::tuned_damage(new,Some("attack")),new/2.);
        }
    }
    #[test]
    fn ruin_matches_frozen_reference() {
        let cases: serde_json::Value =
            serde_json::from_str(include_str!("../../../fixtures/ruin-v48.json")).unwrap();
        for c in cases.as_array().unwrap() {
            let mut r: Run = serde_json::from_value(c["initial"].clone()).unwrap();
            crate::events::begin();
            let p = r.player.id;
            let result = if c["operation"] == "world" {
                crate::monster_horn::world_turn(&mut r);
                true
            } else if c["operation"] == "offscreen" {
                crate::offscreen::tick_inactive_floors(&mut r).unwrap();
                true
            } else {
                special_action(&mut r, 10.0, p).unwrap()
            };
            assert_eq!(result, c["result"].as_bool().unwrap(), "{}", c["kind"]);
            let actual = serde_json::to_value(r).unwrap();
            if !crate::storage::canonical_equal(&actual, &c["expected"]) {
                std::fs::write(
                    "/tmp/ruin-native.json",
                    serde_json::to_vec(&actual).unwrap(),
                )
                .unwrap();
                std::fs::write(
                    "/tmp/ruin-source.json",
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
