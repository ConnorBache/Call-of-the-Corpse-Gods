//! Authored Bloodmancer, Witch and Dryad spell phases and target ranking.
use crate::{
    Actor, Run,
    engine::{self, actor, actor_mut_trusted, condition},
    movement::DIRECTIONS,
};
fn has(a: &Actor, t: &str) -> bool {
    a.abilities.iter().any(|s| s == &format!("enemy:beast:{t}"))
}
fn distance(r: &Run, a: &Actor, b: &Actor) -> f64 {
    crate::portals::actor_distance(r, a, b)
}
fn report(r: &mut Run, a: &Actor, b: &Actor, message: &str) {
    let _chronicle_root=crate::ally_chronicle::attack_scope(r);
    let hostile=(a.id==r.player.id||a.state=="ally")!=(b.id==r.player.id||b.state=="ally");
    let (_chronicle,sight)=crate::ally_chronicle::fight(r,a,b,hostile);
    let (av,bv)=sight.unwrap_or_else(||(crate::vision::visible_actor(r,a),crate::vision::visible_actor(r,b)));
    if r.player.x >= 0.0
        && (a.id == r.player.id || b.id == r.player.id || av || bv)
    {
        engine::log(
            r,
            format!(
                "{} {}",
                if a.id == r.player.id {
                    "You"
                } else if av {
                    &a.name
                } else {
                    "Something unseen"
                },
                message
            ),
            if a.id == r.player.id {
                "player"
            } else {
                "enemy"
            },
        );
    }
}

/// Attribute a real heal without giving away an endpoint the player cannot see.
fn report_heal(r: &mut Run, caster: &Actor, target: &Actor) {
    if r.player.x < 0. { return; }
    let caster_is_player = caster.id == r.player.id;
    let target_is_player = target.id == r.player.id;
    let (_chronicle,sight)=crate::ally_chronicle::fight(r,caster,target,false);
    let (av,bv)=sight.unwrap_or_else(||(crate::vision::visible_actor(r,caster),crate::vision::visible_actor(r,target)));
    let sees_caster = caster_is_player || av;
    let sees_target = target_is_player || bv;
    if !sees_caster && !sees_target { return; }
    let source = if caster_is_player { "You" } else if sees_caster {
        crate::actor_presentation::name(r, caster)
    } else { "Something unseen" };
    let message = if target_is_player {
        format!("{source} healed you.")
    } else if sees_target {
        let name = crate::actor_presentation::name(r, target);
        if crate::half_here::is_clone(target) {
            format!("{source} healed {name}.")
        } else {
            format!("{source} healed the {name}.")
        }
    } else {
        format!("{source} {} a healing spell.", if caster_is_player { "cast" } else { "casts" })
    };
    engine::log(r, message, if caster_is_player { "player" } else { "enemy" });
}
fn pull_one(r: &mut Run, a: &Actor, b: &Actor) -> Result<bool, String> {
    if crate::revision50_combat::oblivious_blocks(r,b,Some(a)) {return Ok(false);}
    let mut chosen = None;
    let mut best = f64::INFINITY;
    for d in DIRECTIONS {
        let x = b.x + d.x as f64;
        let y = b.y + d.y as f64;
        if !crate::travel::passable(r, b, x, y)
            || std::iter::once(&r.player)
                .chain(r.actors_at(r.depth))
                .any(|other| {
                    other.id != b.id
                        && !other.dead.value_or(false)
                        && other.hp > 0.0
                        && crate::dreamwalking::same_plane(r, b, other)
                        && crate::portals::same_position(r, other, x, y)
                })
        {
            continue;
        }
        let arrivals=crate::portals::step_options(r,b,x,y);
        if !arrivals.iter().all(|&(rx,ry)|crate::travel::passable(r,b,rx,ry)){continue}
        let dist=arrivals.iter().map(|&(rx,ry)|crate::portals::point_distance(r,a,rx,ry)).fold(0.,f64::max);
        if dist < distance(r, a, b) && dist < best {
            best = dist;
            chosen = Some(d)
        }
    }
    let Some(d) = chosen else { return Ok(false) };
    let previous = b.conditions.get("forcedMove").copied();
    actor_mut_trusted(r, b.id)
        .unwrap()
        .conditions
        .insert("forcedMove".into(), 1.0);
    let result = engine::move_actor(r, b.id, d.x as f64, d.y as f64, false).map_err(|e| e.0);
    if let Some(target) = engine::actor_any_mut(r, b.id) {
        if let Some(previous) = previous {
            target.conditions.insert("forcedMove".into(), previous);
        } else {
            target.conditions.shift_remove("forcedMove");
        }
    }
    result
}
pub const BLOOD_WREST_READY: &str = "bloodWrestReadyAt";
pub const HEMOPHILIA_READY: &str = "bloodHemophiliaReadyAt";
pub const HEMOMANCER_COOLDOWN: u8 = 4;

pub fn split_hemomancer(r: &Run) -> bool {
    crate::enemy_traits::enemy_energy_v1(r) && r.hemomancer_split_birth == crate::Field::Value(true)
}

/// New-run unlimited Witchcraft and Unicorn-only Hornlight tuning.
pub fn long_enemy_casts(r: &Run) -> bool {
    crate::witch::short_cooldowns(r) && r.long_enemy_casts_birth == crate::Field::Value(true)
}

fn settle_spell(r: &mut Run, id: f64, split: bool, name: &str, bloodmancer: bool, phase: f64) {
    let tick = r.tick;
    let cooldown = if bloodmancer { 3 } else { crate::witch::witchcraft_cooldown(crate::witch::short_cooldowns(r)) };
    // The target's forced fall can leave the caster on the origin floor.
    if let Some(caster) = engine::actor_any_mut(r, id) {
        if split {
            let key = if name == "Blood Wrest" { BLOOD_WREST_READY } else { HEMOPHILIA_READY };
            caster.conditions.insert(key.into(), tick + f64::from(HEMOMANCER_COOLDOWN));
        } else {
            let next_phase = if bloodmancer { phase + 1. } else { phase % 3. + 1. };
            caster.conditions.insert("monsterSpellPhase".into(), next_phase);
            caster.conditions.insert("monsterSpellReadyAt".into(), tick + f64::from(cooldown));
        }
        caster.conditions.insert("rangedRecovery".into(), 1.);
    }
}

pub fn special_action(r: &mut Run, id: f64, target: f64) -> Result<bool, String> {
    let a = actor(r, id).ok_or("Spell actor missing")?.clone();
    let b = actor(r, target).ok_or("Spell target missing")?.clone();
    let bloodmancer = has(&a, "bloodmancy");
    if (!bloodmancer && !has(&a, "witch"))
        || crate::abilities::unspeak_blocks_cooldowns(r, &a)
        || a.dead.value_or(false)
        || a.hp <= 0.0
        || b.dead.value_or(false)
        || b.hp <= 0.0
        || !crate::monster_horn::permitted(r, &a, &b)
        || !crate::vision::line_of_sight(r, &a, &b)
    {
        return Ok(false);
    }
    let split = bloodmancer && split_hemomancer(r);
    let phase = condition(&a, "monsterSpellPhase");
    let name = if split {
        let pull = r.tick >= condition(&a, BLOOD_WREST_READY);
        let curse = r.tick >= condition(&a, HEMOPHILIA_READY);
        // Prefer pulling distant prey; in melee, prefer the curse. Neither
        // decision looks at or advances the old shared alternation phase.
        if pull && (!curse || distance(r, &a, &b) > std::f64::consts::SQRT_2) {
            "Blood Wrest"
        } else if curse {
            "Hemophilia"
        } else {
            return Ok(false);
        }
    } else {
        if r.tick < condition(&a, "monsterSpellReadyAt") {
            return Ok(false);
        }
        if bloodmancer {
            if phase % 2. == 0. { "Blood Wrest" } else { "Hemophilia" }
        } else {
            match phase % 3. { 0. => "Slowness", 1. => "Hemophilia", _ => "Poison" }
        }
    };
    // Same bounded projectile routing/visibility as before, no distance cap
    // for either of the new Bloodmancy actions.
    let range = if split || (!bloodmancer && long_enemy_casts(r)) { f64::INFINITY } else { 7. };
    if crate::projectiles::possible_shot_range(r, &a, &b, range).is_none()
        || !crate::monster_horn::spell_spend(r, id, 8.)
    {
        return Ok(false);
    }
    let actual = crate::projectiles::trace_committed_from_actor(r, &a, b.x, b.y);
    let actual_range = crate::projectiles::traveled_distance(r, &a, b.x, b.y, &actual);
    let Some((target, b)) = actual.actor_id.filter(|_| actual_range <= range)
        .and_then(|id| actor(r, id).cloned().map(|b| (id, b))) else {
        settle_spell(r, id, split, name, bloodmancer, phase);
        crate::monster_horn::report_cast(r,&a,&b,name);
        crate::events::actor_event(r,&a,"projectile","Spell dissipates",Some(crate::events::EventPoint{x:actual.x,y:actual.y}),None);
        return Ok(true);
    };
    // A spell has reached this actual actor after projectile routing. Preserve
    // payment, phase advancement and recovery without applying biological state.
    if crate::revision50_nightmares::strike(r, target) {
        settle_spell(r, id, split, name, bloodmancer, phase);
        crate::monster_horn::report_cast(r,&a,&b,name);
        crate::events::actor_event(r,&a,"projectile","Hallucination dissolves",Some((&b).into()),None);
        return Ok(true);
    }
    if bloodmancer {
        if name == "Blood Wrest" {
            let cast_depth = r.depth;
            let source_seen = crate::vision::visible_actor(r, &a);
            let pulled = pull_one(r, &a, &b)?;
            let message = if pulled {
                "wrests its prey one square closer with blood magic."
            } else {
                "casts Blood Wrest, but there is no room to pull its prey closer."
            };
            if r.depth == cast_depth {
                if let Some(after)=actor(r,target) {
                    if after.x!=b.x || after.y!=b.y {crate::events::cue(r,after,"E04","root-crimson",crate::events::Stage::Special,&[(&b).into(),after.into()]);}
                    else if !pulled {crate::animation_enemy::mark(r,after,"E04","rejected-crimson",crate::events::Stage::Special);}
                }
                let b = actor(r, target).unwrap_or(&b).clone();
                report(r, &a, &b, message);
                crate::events::actor_event(r, &a, "projectile", "Blood wrest", Some((&b).into()), None);
            } else if a.id == r.player.id || b.id == r.player.id || source_seen {
                // The forced fall was already presented by travel. Use the cast's
                // origin-floor knowledge for the log, never its map coordinates.
                let name = if a.id == r.player.id { "You" } else if source_seen { &a.name } else { "Something unseen" };
                engine::log(r,format!("{name} {message}"),if a.id==r.player.id {"player"} else {"enemy"});
            }
        } else {
            crate::monster_statuses::apply_curse(r, target, "hemophilia", 20.0, id);
            report(r, &a, &b, "curses its prey with hemophilia.");
            if crate::events::enabled(r) {crate::events::actor_event(r,&a,"projectile","Hemophilia",Some((&b).into()),None);}
        }
        settle_spell(r, id, split, name, bloodmancer, phase);
        return Ok(true);
    } else {
        let phase = phase % 3.0;
        let (key, label, duration) = if phase == 0.0 {
            ("slowed", "Slowed", 5.0)
        } else if phase == 1.0 {
            ("hemophilia", "Hemophilia", 20.0)
        } else {
            ("poisoned", "Poisoned", 20.0)
        };
        crate::monster_statuses::apply_curse(r, target, key, duration, id);
        actor_mut_trusted(r, id)
            .unwrap()
            .conditions
            .insert("monsterSpellPhase".into(), phase + 1.0);
        report(
            r,
            &a,
            &b,
            &format!(
                "casts {} on its prey.",
                if phase == 0.0 {
                    "slowness"
                } else if phase == 1.0 {
                    "hemophilia"
                } else {
                    "poison"
                }
            ),
        );
        crate::events::actor_event(r, &a, "projectile", label, Some((&b).into()), None);
    }
    let ready = r.tick + f64::from(crate::witch::witchcraft_cooldown(crate::witch::short_cooldowns(r)));
    let a = actor_mut_trusted(r, id).unwrap();
    a.conditions
        .insert("monsterSpellReadyAt".into(), ready);
    a.conditions.insert("rangedRecovery".into(), 1.0);
    Ok(true)
}
/// One stable lowest-health-ratio scan with source actor-ID tie ordering.
pub fn dryad_heal_cooldown(r: &Run) -> u8 {
    if crate::enemy_traits::enemy_energy_v1(r) { 5 } else { 2 }
}
pub fn heal_others(r: &mut Run, id: f64) -> Result<bool, String> {
    let a = actor(r, id).ok_or("Dryad missing")?.clone();
    let cooldown=f64::from(dryad_heal_cooldown(r));
    if r.tick < condition(&a, "monsterHealReadyAt")
        || crate::abilities::unspeak_blocks_cooldowns(r, &a)
        || (crate::dreamwalking::enabled(r) && crate::dreamwalking::is_body(&a))
    {
        return Ok(false);
    }
    let aligned = |b: &Actor| {
        !crate::revision50_control_amulets::hostile(r,&a,b)
    };
    let mut target: Option<Actor> = None;
    for b in std::iter::once(&r.player).chain(r.actors_at(r.depth)) {
        if b.id == id
            || b.dead.value_or(false)
            || b.hp <= 0.0
            || !crate::dreamwalking::same_plane(r, &a, b)
            || !aligned(b)
            || b.hp >= b.max_hp
            || crate::divine_environment::healing_suppressed(r, b)
            || distance(r, &a, b) > 6.0
            || !crate::vision::line_of_sight(r, &a, b)
            || (crate::events::enabled(r) && crate::projectiles::possible_shot_range(r,&a,b,6.).is_none())
        {
            continue;
        }
        if target.as_ref().is_none_or(|c| {
            b.hp / b.max_hp < c.hp / c.max_hp || (b.hp / b.max_hp == c.hp / c.max_hp && b.id < c.id)
        }) {
            target = Some(b.clone());
        }
    }
    let Some(b) = target else { return Ok(false) };
    if !crate::monster_horn::spell_spend(r, id, 5.0) {
        return Ok(false);
    }
    if crate::events::enabled(r) {
        let landed=crate::projectiles::trace_committed_from_actor(r,&a,b.x,b.y);
        let cells=crate::events::take_path(&a);let serial=crate::events::emission_serial();
        crate::events::travel(r,&a,"E17","line-grow",&cells,crate::events::Delivery::Magic,None);
        // Keep travel metadata clipped to observable terrain as well as its cells.
        if let Some(end)=cells.iter().rev().find(|p|crate::vision::directly_visible_tile(r,p.x as usize,p.y as usize)) {
            crate::events::decorate(serial,"E17","line-grow",end.clone(),"#40ff60",Some((&a).into()));
        }
        if landed.actor_id!=Some(b.id) {
            let ready=r.tick+cooldown;actor_mut_trusted(r,id).unwrap().conditions.insert("monsterHealReadyAt".into(),ready);
            // A paid route miss still casts; the successful branch names the healed ally.
            crate::monster_horn::report_cast(r, &a, &b, "Healing Grove");
            return Ok(true);
        }
    }
    let owner = crate::half_here::owner_id(r, &b);
    let heal_amount = crate::balance52::local_amount(r, &a, "monsterHealAmount", 25.);
    let recipient = actor_mut_trusted(r, owner).unwrap();
    let before_hp=recipient.hp;
    recipient.hp = (recipient.hp + heal_amount).min(recipient.max_hp);
    let healed=recipient.hp>before_hp;
    crate::half_here::sync(r);
    let tick = r.tick;
    actor_mut_trusted(r, id)
        .unwrap()
        .conditions
        .insert("monsterHealReadyAt".into(), tick + cooldown);
    let b = actor(r, b.id).unwrap_or(&b).clone();
    if r.simulation_revision.value_or(29.) < 52. {
        report(r, &a, &b, "restores an injured companion.");
    } else if healed {
        report_heal(r, &a, &b);
    }
    if crate::events::enabled(r) {
        if healed {
            crate::animation_enemy::mark(r,&b,"E17","stitch-green",crate::events::Stage::Health);
        }
    } else {crate::events::actor_event(r, &a, "heal", "Healing", Some((&b).into()), None);}
    Ok(true)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn hemomancer_room() -> Run {
        let mut r: Run = serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision = 52.0.into();
        r.apollyon_route_birth = true.into();
        r.enemy_energy_v1 = true.into();
        r.hemomancer_split_birth = true.into();
        r.player.x = 25.;
        r.player.y = 10.;
        r.player.conditions.clear();
        let f = r.floor_mut().unwrap();
        f.tiles.fill("floor".into());
        f.lights.fill(100.);
        f.doors = crate::Field::Missing;
        f.portals = crate::Field::Missing;
        f.non_euclidean = crate::Field::Missing;
        let d = r.depth;
        r.actors_at_mut(d).clear();
        let mut a = crate::population::create_actor_revision(
            "hemogoblin-bloodmancer", 900., 10., 10., false, 52.,
        ).unwrap();
        a.state = "hunting".into();
        r.actors_at_mut(d).push(a);
        r
    }

    #[test]
    fn hemomancer_spell_cooldowns_are_independent_at_long_range() {
        let mut r = hemomancer_room();
        let t = r.tick;
        let p = r.player.id;
        let energy = actor(&r, 900.).unwrap().energy;
        assert!(special_action(&mut r, 900., p).unwrap());
        assert_eq!((r.player.x, r.player.y), (24., 10.));
        let caster = actor(&r, 900.).unwrap();
        assert_eq!(condition(caster, BLOOD_WREST_READY), t + 4.);
        assert_eq!(condition(caster, HEMOPHILIA_READY), 0.);
        assert_eq!(condition(caster, "rangedRecovery"), 1.);

        r.tick = t + 2.; // After the ordinary ranged recovery action.
        assert!(special_action(&mut r, 900., p).unwrap());
        assert_eq!(condition(&r.player, "hemophilia"), 20.);
        let caster = actor(&r, 900.).unwrap();
        assert_eq!(condition(caster, HEMOPHILIA_READY), t + 6.);
        assert_eq!(condition(caster, BLOOD_WREST_READY), t + 4.);
        assert!(!caster.conditions.contains_key("monsterSpellPhase"));
        assert_eq!(caster.energy, energy - 16.);

        r.tick = t + 3.;
        assert!(!special_action(&mut r, 900., p).unwrap());
        r.tick = t + 4.;
        assert!(special_action(&mut r, 900., p).unwrap());
        let caster = actor(&r, 900.).unwrap();
        assert_eq!(condition(caster, BLOOD_WREST_READY), t + 8.);
        assert_eq!(condition(caster, HEMOPHILIA_READY), t + 6.);
        assert_eq!(caster.energy, energy - 24.);
    }

    #[test]
    fn hemomancer_long_range_still_requires_clear_shot_and_legacy_keeps_its_cap() {
        let mut r = hemomancer_room();
        let p = r.player.id;
        let energy = actor(&r, 900.).unwrap().energy;
        let f = r.floor_mut().unwrap();
        let wall = 10 * f.width() + 13;
        f.tiles[wall] = "wall".into();
        assert!(!special_action(&mut r, 900., p).unwrap());
        assert_eq!(actor(&r, 900.).unwrap().energy, energy);
        r.floor_mut().unwrap().tiles[wall] = "floor".into();
        r.hemomancer_split_birth = crate::Field::Missing;
        assert!(!special_action(&mut r, 900., p).unwrap());
        r.player.x = 16.;
        assert!(special_action(&mut r, 900., p).unwrap());
        let caster = actor(&r, 900.).unwrap();
        assert_eq!(condition(caster, "monsterSpellReadyAt"), r.tick + 3.);
        assert_eq!(condition(caster, "monsterSpellPhase"), 1.);
        assert_eq!(condition(caster, BLOOD_WREST_READY), 0.);
    }
    #[test]
    fn dryad_five_turn_cooldown_preserves_heal_and_energy() {
        let mut r: Run = serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision=52.0.into();
        r.apollyon_route_birth=true.into();
        assert_eq!(dryad_heal_cooldown(&r),2);
        r.enemy_energy_v1=true.into();
        r.player.hp=10.;r.player.max_hp=100.;
        r.player.x=12.;r.player.y=10.;r.player.conditions.clear();
        let f=r.floor_mut().unwrap();
        f.tiles.fill("floor".into());f.lights.fill(100.);f.doors=crate::Field::Missing;
        f.portals=crate::Field::Missing;f.non_euclidean=crate::Field::Missing;
        let d=r.depth;
        r.actors_at_mut(d).clear();
        let mut a=crate::population::create_actor_revision("dryad",900.,10.,10.,false,52.).unwrap();
        a.state="ally".into();
        let energy=a.energy;
        r.actors_at_mut(d).push(a);
        let t=r.tick;
        assert!(heal_others(&mut r,900.).unwrap());
        assert_eq!(r.player.hp,35.);
        assert_eq!(actor(&r,900.).unwrap().energy,energy-5.);
        assert_eq!(condition(actor(&r,900.).unwrap(),"monsterHealReadyAt"),t+5.);
        r.tick=t+4.;
        assert!(!heal_others(&mut r,900.).unwrap());
        assert_eq!(actor(&r,900.).unwrap().energy,energy-5.);
        r.tick=t+5.;
        assert!(heal_others(&mut r,900.).unwrap());
        assert_eq!(r.player.hp,60.);
    }
    #[test]
    fn dream_plane_dryad_heals_only_a_native_endpoint() {
        let mut r: Run = serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision = 34.0.into();
        r.player.hp = 50.; r.player.max_hp = 100.; r.player.conditions.clear();
        r.dreamwalking = crate::dreamwalking::State { active: true, depth: 1., ..Default::default() }.into();
        let (x, y) = (r.player.x, r.player.y);
        let healer = r.actors_at_mut(1.).first_mut().unwrap();
        healer.x = x + 1.; healer.y = y; healer.state = "ally".into();
        healer.hp = healer.max_hp; healer.energy = 100.; healer.conditions.clear();
        healer.abilities = vec!["enemy:beast:dryad".into()];
        let id = healer.id;
        assert!(!heal_others(&mut r, id).unwrap());
        assert_eq!(r.player.hp, 50.);
        assert_eq!(actor(&r, id).unwrap().energy, 100.);
        let mut body = r.player.clone(); body.id = 90.; body.state = "ally".into();
        body.conditions.insert("phantasmiiBody".into(), 1.);
        body.conditions.insert("halfHereOwner".into(), r.player.id);
        r.dreamwalking.as_mut().unwrap().body_id = Some(body.id);
        r.actors_at_mut(1.).push(body);
        assert!(heal_others(&mut r, id).unwrap());
        assert_eq!(r.player.hp, 75.);
        assert_eq!(actor(&r, 90.).unwrap().hp, 75.);
        assert_eq!(actor(&r, id).unwrap().energy, 95.);
    }
    #[test]
    fn caster_spells_match_frozen_reference() {
        let cases: serde_json::Value =
            serde_json::from_str(include_str!("../../../fixtures/caster-spells-v48.json")).unwrap();
        for c in cases.as_array().unwrap() {
            let mut r: Run = serde_json::from_value(c["initial"].clone()).unwrap();
            crate::events::begin();
            let result = if c["operation"] == "heal" {
                crate::monster_caster::turn(&mut r, 10.0, None, false).unwrap()
            } else {
                let p = r.player.id;
                special_action(&mut r, 10.0, p).unwrap()
            };
            assert_eq!(result, c["result"].as_bool().unwrap(), "{}", c["kind"]);
            let actual = serde_json::to_value(r).unwrap();
            if !crate::storage::canonical_equal(&actual, &c["expected"]) {
                std::fs::write(
                    "/tmp/spells-native.json",
                    serde_json::to_vec(&actual).unwrap(),
                )
                .unwrap();
                std::fs::write(
                    "/tmp/spells-source.json",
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
