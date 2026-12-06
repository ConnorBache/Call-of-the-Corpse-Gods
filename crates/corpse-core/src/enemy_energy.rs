//! New-run monsters use their action and cooldown rules, not an energy pool.
use crate::{Actor, Field, Run};

pub fn enabled(r: &Run) -> bool {
    crate::saidribee_queen::heartless_summons_enabled(r)
        && r.no_enemy_energy_birth == Field::Value(true)
}

/// Preserve player-owned bodies and player-created allied constructs. A monster
/// that the player has charmed remains a monster, with the same free abilities.
pub fn has_no_pool(r: &Run, a: &Actor) -> bool {
    enabled(r) && a.id != r.player.id && !crate::half_here::is_clone(a)
        && !crate::dreamwalking::is_body(a) && a.name != "Mini-Me"
}

pub(crate) fn affordable(r: &Run, a: &Actor, cost: f64) -> bool {
    has_no_pool(r, a) || a.energy >= cost
}

pub(crate) fn initialize(r: &Run, a: &mut Actor) {
    if has_no_pool(r, a) {
        a.energy = 0.;
        a.stats.max_energy = 0.;
        a.conditions.shift_remove("maxAbilityCost");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{actor, actor_mut_trusted, condition};

    #[test]
    fn live_monsters_have_no_energy_pool_and_keep_casts_silence_and_cooldowns() {
        let mut r = crate::startup::create_avatar_run("0-5-11:enemy-energy").unwrap();
        // Exercise the historical cooldown-only casting path, not the current passive.
        r.bombardier_retaliation_from = Field::Missing;
        assert!(enabled(&r));
        assert!(r.player.energy > 0.);
        assert!(r.player.stats.max_energy > 0.);
        assert!(r.actors_at(r.depth).iter().any(|a| a.hp > 0.));
        assert!(r.actors.values().flat_map(|floor| floor.iter()).all(|a| a.energy == 0. && a.stats.max_energy == 0.));
        r.player.x = 14.;
        r.player.y = 10.;
        r.player.max_hp = 100_000.;
        r.player.base_max_hp = 100_000.0.into();
        r.player.hp = 100_000.;
        r.player.abilities.clear();
        r.player.active.clear();
        let player = r.player.id;
        let starting_energy = r.player.energy;
        let f = r.floor_mut().unwrap();
        f.tiles.fill("floor".into());
        f.lights.fill(100.);
        f.portals = Field::Missing;
        f.non_euclidean = Field::Missing;
        f.doors = Field::Missing;
        r.tick = 100.;
        let id = r.next_id;
        r.next_id += 1.;
        let mut beetle = crate::population::create_actor_revision("bombardier", id, 10., 10., false, 52.).unwrap();
        initialize(&r, &mut beetle);
        *r.actors_at_mut(r.depth) = vec![beetle];
        actor_mut_trusted(&mut r, id).unwrap().conditions.insert("silenced".into(), 1.);
        assert!(!crate::monster_bombardier::special_action(&mut r, id, player).unwrap());
        actor_mut_trusted(&mut r, id).unwrap().conditions.shift_remove("silenced");
        assert!(crate::monster_bombardier::special_action(&mut r, id, player).unwrap());
        assert_eq!(r.player.energy, starting_energy);
        let beetle = actor(&r, id).unwrap();
        assert_eq!(beetle.energy, 0.);
        assert_eq!(condition(beetle, crate::monster_bombardier::DETONATE_READY), 150.);
        r.tick = 149.;
        assert!(!crate::monster_bombardier::special_action(&mut r, id, player).unwrap());
        r.tick = 150.;
        assert!(crate::monster_bombardier::special_action(&mut r, id, player).unwrap());
    }

    #[test]
    fn zero_energy_witches_and_pale_birthers_can_summon() {
        let mut r = crate::startup::create_avatar_run("0-5-11:zero-energy-birth").unwrap();
        let id = r.next_id;
        r.next_id += 1.;
        r.player.x = 14.;
        r.player.y = 10.;
        let f = r.floor_mut().unwrap();
        f.tiles.fill("floor".into());
        f.lights.fill(100.);
        f.portals = Field::Missing;
        f.non_euclidean = Field::Missing;
        f.doors = Field::Missing;
        let player = r.player.id;
        for (kind, count) in [("witch", 1), ("pale:Birther", 2), ("pale:Greater Birther", 2)] {
            let mut a = crate::population::create_actor_revision(kind, id, 10., 10., false, 52.).unwrap();
            a.state = "hunting".into();
            crate::enemy_traits::apply_enemy_birth_rules(&r, &mut a);
            initialize(&r, &mut a);
            *r.actors_at_mut(r.depth) = vec![a];
            if kind == "witch" {
                assert!(crate::witch::summon(&mut r, id, player).unwrap());
            } else {
                assert!(crate::ai::automatic_birth_twins(&mut r, id, true).unwrap());
            }
            assert_eq!(r.actors_at(r.depth).len(), count+1);
            assert!(r.actors_at(r.depth).iter().all(|a| a.energy == 0. && a.stats.max_energy == 0.));
        }
    }
    fn unspeak_test_room() -> Run {
        let mut r = crate::startup::create_avatar_run("0-5-11:enemy-energy-unspeak").unwrap();
        assert!(crate::abilities::unspeak_cooldowns_enabled(&r));
        r.tick = 100.;
        r.player.x = 14.; r.player.y = 10.;
        r.player.hp = 1_000.; r.player.max_hp = 1_000.;
        r.player.active.clear();
        r.player.conditions.clear();
        r.offers.clear();
        let f = r.floor_mut().unwrap();
        f.tiles.fill("floor".into()); f.lights.fill(100.);
        f.environment = Field::Missing;
        f.portals = Field::Missing;
        f.non_euclidean = Field::Missing;
        f.doors = Field::Missing;
        r
    }

    fn unspeak_test_enemy(r: &mut Run, kind: &str) -> f64 {
        let id = r.next_id;
        r.next_id += 1.;
        let mut a = crate::population::create_actor_revision(kind, id, 10., 10., false, 52.).unwrap();
        a.state = "hunting".into();
        crate::enemy_traits::apply_enemy_birth_rules(r, &mut a);
        initialize(r, &mut a);
        *r.actors_at_mut(r.depth) = vec![a];
        r.player.active.push("dawel-unspeak".into());
        r.player.conditions.insert("unspeakTarget".into(), id);
        assert!(crate::abilities::unspeak_blocks_cooldowns(r, actor(r,id).unwrap()));
        assert!(!crate::abilities::energy_activation_silenced(r, actor(r,id).unwrap()));
        id
    }

    #[test]
    fn unspeak_cooldowns_blocks_timed_casts_without_spending_or_restarting_timers() {
        let baseline = unspeak_test_room();
        for kind in ["witch", "saidribee-queen", "pale:Birther", "dragon", "valta"] {
            let mut r = baseline.clone();
            let id = unspeak_test_enemy(&mut r, kind);
            let target = r.player.id;
            if kind == "valta" {
                actor_mut_trusted(&mut r,id).unwrap().conditions.insert("laserCharge".into(),1.);
            }
            let cast = |r: &mut Run| match kind {
                "witch" => crate::witch::summon(r, id, target).unwrap(),
                "saidribee-queen" => crate::saidribee_queen::summon(r, id, target).unwrap(),
                "pale:Birther" => crate::ai::automatic_birth_twins(r, id, true).unwrap(),
                "dragon" => crate::monster_inventor::breathe_fire(r, id, target).unwrap(),
                "valta" => crate::monster_moon::special_action(r, id, target, false).unwrap(),
                _ => unreachable!(),
            };
            let before = serde_json::to_vec(&r).unwrap();
            assert!(!cast(&mut r), "{kind}");
            assert_eq!(serde_json::to_vec(&r).unwrap(), before, "{kind}");
            r.player.active.clear();
            assert!(cast(&mut r), "{kind} casts immediately when released");
        }
        let mut r = baseline;
        let id = unspeak_test_enemy(&mut r, "banshee");
        let entry = r.tick - 30.;
        r.floor_mut().unwrap().monster_entry_tick = entry.into();
        crate::lifecycle::world_turn(&mut r).unwrap();
        assert_eq!(condition(actor(&r,id).unwrap(),"monsterBansheeLastShriek"),0.);
        r.player.active.clear();
        crate::lifecycle::world_turn(&mut r).unwrap();
        assert_eq!(condition(actor(&r,id).unwrap(),"monsterBansheeLastShriek"),r.tick);
    }

    #[test]
    fn unspeak_cooldowns_leaves_distant_spit_and_legacy_rules_intact() {
        let mut r = unspeak_test_room();
        let id = unspeak_test_enemy(&mut r, "pale:Greater Spitter");
        let target = r.player.id;
        let mut legacy = r.clone();
        legacy.unspeak_cooldowns_birth = Field::Missing;
        assert!(!crate::abilities::unspeak_cooldowns_enabled(&legacy));
        assert!(!crate::abilities::unspeak_blocks_cooldowns(&legacy, actor(&legacy,id).unwrap()));
        assert!(crate::ai::enemy_action_options(&mut r, id, target, false).unwrap());
        assert_eq!(condition(actor(&r,id).unwrap(),"rangedRecovery"),1.);
        assert_eq!(condition(actor(&r,id).unwrap(),crate::enemy_traits::GAS_SHOT_READY),0.);
        assert!(crate::ai::enemy_action_options(&mut legacy, id, target, false).unwrap());
        assert!(condition(actor(&legacy,id).unwrap(),crate::enemy_traits::GAS_SHOT_READY) > legacy.tick);
    }

}
