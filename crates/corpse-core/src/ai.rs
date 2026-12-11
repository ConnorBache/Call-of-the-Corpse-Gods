//! Stable actor phase snapshots. Normal order preserves floor order; haste sorts IDs first.
use crate::model::Actor;
pub fn phase_order(actors: &[Actor], haste: bool) -> Vec<f64> {
    let mut indices: Vec<_> = (0..actors.len()).collect();
    if haste {
        indices.sort_by(|a, b| actors[*a].id.total_cmp(&actors[*b].id));
    }
    indices
        .iter()
        .filter(|i| actors[**i].state == "ally")
        .chain(indices.iter().filter(|i| actors[**i].state != "ally"))
        .filter(|i| !crate::revision50_nightmares::is_decoy(&actors[**i]))
        .map(|i| actors[*i].id)
        .collect()
}
pub fn is_hasted(a: &Actor) -> bool {
    condition(a,"slowed") <= 0. && legacy_haste_source(a)
}

fn legacy_haste_source(a:&Actor)->bool {
    condition(a,"hasted") > 0. || is_fast(a)
        || a.active.iter().any(|id| id == "etill-rushing-torrent")
}

fn haste_source(r:&Run,a:&Actor)->bool {
    (if r.simulation_revision.value_or(29.) >= 52. {
        condition(a, "hasted") > 0. || a.active.iter().any(|id| id == "etill-rushing-torrent")
    } else { legacy_haste_source(a) })
        || crate::pollen::hastes(r,a)
        || crate::revision52_swimming::grants_haste(r, a)
        || crate::balance_rules::sleep_walk_active(r, a)
        || (a.abilities.iter().any(|id| id == "dawel-step-through-shadows")
            && !r.actors_at(r.depth).iter().any(|b| {
                !b.dead.value_or(false) && b.hp > 0. && b.state != "ally"
                    && b.state != "neutral" && b.conditions.get("seesPlayer") == Some(&1.0)
                    && crate::vision::detection_chance(r, b, a) > 0.0
            }))
}

fn innate_slow(a:&Actor)->bool {
    a.abilities.iter().any(|id| matches!(id.as_str(),"enemy:beast:slow"|"enemy:pale:slow"))
}

pub fn slow_source(r:&Run,a:&Actor)->bool {
    condition(a,"slowed") > 0. || innate_slow(a) || crate::rooms_first::blizzard_slows(r,a)
}

/// An upshift and a downshift give ordinary timing. The birth rule keeps
/// timing identical when loading or replaying runs from before this change.
pub fn speed_effects_cancel(r:&Run,a:&Actor)->bool {
    r.rooms_first_blizzard_birth.value_or(false) && slow_source(r,a)
        && (is_fast(a) || haste_source(r,a))
}

pub fn effective_slow(r:&Run,a:&Actor)->bool {
    slow_source(r,a) && !speed_effects_cancel(r,a)
}

pub fn is_hasted_in(r:&Run,a:&Actor)->bool {
    if condition(a,"slowed")>0. || crate::rooms_first::blizzard_slows(r,a)
        || (r.rooms_first_blizzard_birth.value_or(false) && innate_slow(a)) {return false;}
    haste_source(r,a)
}
/// Innate movement speed is not a second complete action. Vampire Bat form
/// retains its existing movement benefit without being reported as Haste.
pub fn is_fast(a: &Actor) -> bool {
    a.abilities.iter().any(|id| id == "enemy:beast:fast") || crate::monster_vampire::flying(a)
}
pub fn fast_movement_enabled(r: &crate::Run, a: &Actor) -> bool {
    r.simulation_revision.value_or(29.) >= 52. && is_fast(a)
        && condition(a, "slowed") <= 0. && !crate::rooms_first::blizzard_slows(r,a)
        && !a.abilities.iter().any(|id| id == "enemy:beast:slow" || id == "enemy:pale:slow")
}
use crate::{Field, Run, combat, engine::condition, vision};
pub fn sleeping(a: &Actor) -> bool {
    a.state == "sleeping"
        || (a.state == "ally" && condition(a, "monsterAllyRest") == 1.0)
        || (a.state == "neutral" && condition(a, "monsterRecoverySleep") == 1.0)
}
pub fn wake(a: &mut Actor, restart: bool) {
    if a.state == "sleeping" {
        a.state = "wandering".into();
    }
    a.conditions.shift_remove("monsterRecoverySleep");
    a.conditions.shift_remove("monsterAllyRest");
    if restart && a.state != "ally" && condition(a, "halfHereClone") != 1.0 {
        a.conditions.insert("monsterUnseenTurns".into(), 0.0);
    }
}
pub fn advance_rest(r: &Run, a: &mut Actor, detected: bool) -> bool {
    if a.id == r.player.id
        || a.dead.value_or(false)
        || a.hp <= 0.0
        || (crate::monster_inventor::is_mech(a)
            && !a
                .monster_state
                .as_ref()
                .is_some_and(|s| s.pilot.as_ref().is_some()))
    {
        return false;
    }
    if a.state != "ally" {
        a.conditions.shift_remove("monsterAllyRest");
    }
    if a.state != "sleeping" && a.state != "neutral" {
        a.conditions.shift_remove("monsterRecoverySleep");
    }
    let old = condition(a, "monsterUnseenTurns").clamp(0.0, 20.0);
    if a.state != "ally" {
        a.conditions.insert(
            "monsterUnseenTurns".into(),
            if detected { 0.0 } else { (old + 1.0).min(20.0) },
        );
    }
    let cap = combat::effective_stats(r, a).max_energy;
    if !sleeping(a) {
        if a.state == "ally"
            || (crate::revision51_perception::enabled(r)
                && matches!(a.state.as_str(),"hunting"|"stalking") && a.last_seen.as_ref().is_some())
            || detected
            || a.energy >= cap
            || condition(a, "monsterUnseenTurns") < 20.0
        {
            return false;
        }
        if a.state != "neutral" {
            a.state = "sleeping".into();
        }
        a.conditions.insert("monsterRecoverySleep".into(), 1.0);
        a.last_seen = Field::Missing;
        for k in [
            "targetId",
            "chaseDepth",
            "chaseExitX",
            "chaseExitY",
            "chaseLandingX",
            "chaseLandingY",
            "chaseChasm",
            "stalkGoalX",
            "stalkGoalY",
            "stalkObservedX",
            "stalkObservedY",
            "stalkDx",
            "stalkDy",
            "stalkWait",
            "stalkPeekTick",
        ] {
            a.conditions.shift_remove(k);
        }
        a.conditions.insert("seesPlayer".into(), 0.0);
    }
    if a.energy < cap && !crate::divine_environment::healing_suppressed(r, a) {
        a.energy = (a.energy + 1.0).min(cap);
    }
    if condition(a, "monsterRecoverySleep") == 1.0 && a.energy >= cap {
        wake(a, false);
    }
    true
}
pub fn nearest_ally_enemy<'a>(r: &'a Run, a: &Actor) -> Option<&'a Actor> {
    r.actors_at(r.depth)
        .iter()
        .filter(|b| {
            !b.dead.value_or(false)
                && !crate::man_eating_plant::ignores_target(r,a,b)
                && crate::dreamwalking::same_plane(r,a,b)
                && b.state != "ally"
                && b.state != "neutral"
                && if crate::revision51_perception::enabled(r) {
                    vision::plausibly_visible_actor(r,a,b)
                } else { condition(a, "telepathic") > 0.0
                    || (condition(b, "invisible") <= 0.0 && vision::line_of_sight(r, a, b)) }
        })
        .min_by(|x, y| {
            let dx = crate::portals::actor_distance(r, a, x);
            let dy = crate::portals::actor_distance(r, a, y);
            dx.total_cmp(&dy).then(x.id.total_cmp(&y.id))
        })
}
pub fn should_wake_ally(r: &Run, a: &Actor) -> bool {
    if a.state != "ally" {
        return false;
    }
    if nearest_ally_enemy(r, a).is_some()
        || r.actors_at(r.depth).iter().any(|b| {
            !b.dead.value_or(false)
                && b.hp > 0.0
                && b.state != "ally"
                && b.state != "neutral"
                && vision::visible_actor(r, b)
        })
    {
        return true;
    }
    if crate::abilities::legacy_perfect_ally(r, a) && a.order.as_ref().is_some_and(|s| s == "p") {
        return r.rally.as_ref().is_some_and(|p| p.x != a.x || p.y != a.y);
    }
    if !r.player.dead.value_or(false)
        && (crate::portals::actor_chebyshev(r, a, &r.player) >= 3.0
            || !vision::line_of_sight(r, a, &r.player))
    {
        return true;
    }
    a.abilities.iter().any(|s| s == "enemy:beast:dryad")
        && !crate::abilities::unspeak_blocks_cooldowns(r, a)
        && crate::enemy_energy::affordable(r, a, 5.)
        && r.tick >= condition(a, "monsterHealReadyAt")
        && std::iter::once(&r.player)
            .chain(r.actors_at(r.depth))
            .any(|b| {
                b.id != a.id
                    && !b.dead.value_or(false)
                    && b.hp > 0.0
                    && (b.id == r.player.id || b.state == "ally")
                    && b.hp < b.max_hp
                    && !crate::divine_environment::healing_suppressed(r, b)
                    && crate::portals::actor_distance(r, &a, &b) <= 6.0
                    && vision::line_of_sight(r, a, b)
            })
}

pub fn maximum_ability_cost(a: &Actor) -> f64 {
    crate::enemy_traits::maximum_cost(a)
}
pub fn enemy_action(r: &mut Run, id: f64, target: f64) -> Result<bool, crate::engine::EngineError> {
    enemy_action_options(r, id, target, true)
}
/// Birth branch admission adds O(d) clean or O(A*d + F + H) dirty registry work
/// for the birth batch (at most two); successful action/RNG order is unchanged.
pub fn enemy_action_options(
    r: &mut Run,
    id: f64,
    target: f64,
    allow_approach_blink: bool,
) -> Result<bool, crate::engine::EngineError> {
    use crate::engine::{actor, actor_mut_trusted, enemy_spend, log};
    let a = actor(r, id).unwrap().clone();
    let b = actor(r, target).unwrap().clone();
    if crate::revision50_nightmares::is_decoy(&a) || crate::man_eating_plant::is(&a)
        || crate::man_eating_plant::ignores_target(r,&a,&b) { return Ok(false); }
    let discord = crate::revision50_control_amulets::discord_hostility(r,&a,&b);
    if !crate::dreamwalking::same_plane(r,&a,&b) || crate::dreamwalking::inert(r,&a) || r.status != "playing"
        || condition(&r.player, "deathResolutionBlocked") != 0.0
        || a.dead.value_or(false)
        || b.dead.value_or(false)
        || a.hp <= 0.0
        || b.hp <= 0.0
        || condition(&a, "paralyzed") > 0.0
        || sleeping(&a)
        || (!discord && (a.state == "wandering" || a.state == "neutral"
            || (crate::abilities::legacy_perfect_ally(r, &a) && a.order.as_ref().is_some_and(|s| s == "p"))))
        || id == target
        || !crate::revision50_control_amulets::hostile(r,&a,&b)
        || (condition(&b, "invisible") > 0.0 && condition(&a, "telepathic") <= 0.0)
        || !vision::line_of_sight(r, &a, &b)
    {
        return Ok(false);
    }
    let revision=r.simulation_revision.value_or(29.);
    crate::enemy_traits::initialize_enemy_traits_revision(actor_mut_trusted(r, id).unwrap(),revision);
    let a = actor(r, id).unwrap().clone();
    if crate::monster_grab::deep_water(r, id, target) {
        return Ok(true);
    }
    if a.abilities.iter().any(|id| id == "enemy:beast:fire-breath")
        && (!crate::monster_inventor::is_mech(&a)
            || a.monster_state
                .as_ref()
                .is_some_and(|s| s.pilot.as_ref().is_some()))
    {
        let landing = crate::projectiles::trace_from_actor(r, &a, b.x, b.y);
        if crate::projectiles::reaches_actor(r, &landing, &b)
            && crate::monster_inventor::breathe_fire(r, id, target)
                .map_err(crate::engine::EngineError)?
        {
            return Ok(true);
        }
    }
    if crate::witch::summon(r, id, target).map_err(crate::engine::EngineError)? {
        return Ok(true);
    }
    if crate::saidribee_queen::summon(r, id, target).map_err(crate::engine::EngineError)? {
        return Ok(true);
    }
    if crate::monster_spells::special_action(r, id, target).map_err(crate::engine::EngineError)?
        || crate::monster_grab::hold_action(r, id, target)
    {
        return Ok(true);
    }
    if !a.abilities.iter().any(|s| s == "enemy:beast:hold-only")
        && (crate::monster_bombardier::special_action(r, id, target)
            .map_err(crate::engine::EngineError)?
            || crate::monster_moon::special_action(r, id, target, allow_approach_blink)
                .map_err(crate::engine::EngineError)?
            || crate::monster_grab::water_jet(r, id, target).map_err(crate::engine::EngineError)?
            || crate::monster_ruin::special_action(r, id, target)
                .map_err(crate::engine::EngineError)?
            || crate::monster_horn::special_action(r, id, target)
                .map_err(crate::engine::EngineError)?)
    {
        return Ok(true);
    }
    let unspeaking = crate::abilities::unspeak_blocks_cooldowns(r, &a);
    let exhalation_cooldown = crate::enemy_traits::forceful_exhalation_cooldown(r, &a);
    let exhalation_ready = crate::enemy_traits::FORCEFUL_EXHALATION_READY;
    if a.abilities.iter().any(|id| id == "enemy:pale:breath-boost")
        && (exhalation_cooldown.is_none() || (!unspeaking && r.tick >= condition(&a, exhalation_ready)))
        && enemy_spend(r, id, 10.0)
    {
        let i = a.y as usize * r.floor().unwrap().width() + a.x as usize;
        let gas = crate::environment::breather_gas(r, &a);
        // The paid cast deposits in one cell; propagation is a later world step.
        // Observe that committed delta, never invent a radius around the caster.
        let before=crate::animation_enemy::gas_cell(r, i);
        let before=(before.0==Some(gas),before.1);
        let deposited=crate::environment::add_gas(
            r.floor_mut().unwrap(),
            i,
            gas,
            a.conditions.get("monsterGasBoostVolume").copied().unwrap_or_else(||
                if a.name.starts_with("Greater ") { 160.0 } else { 80.0 }),
            id,
        )
        .map_err(crate::engine::EngineError)?;
        if let Some(turns) = exhalation_cooldown {
            let ready_at = r.tick + f64::from(turns);
            actor_mut_trusted(r, id).unwrap().conditions.insert(exhalation_ready.into(), ready_at);
        }
        if a.id == r.player.id || vision::visible_actor(r, &a) {
            log(
                r,
                if gas == crate::death_gas_rules::GAS {
                    format!("{} exhales a billowing cloud of Death Gas.", a.name)
                } else {
                    format!("{} exhales a billowing cloud of {gas} gas.", a.name)
                },
                "enemy",
            );
        }
        if crate::events::enabled(r) {
            if deposited {crate::animation_enemy::gas_deposited(r,&a,i,before,gas,"E57");}
        } else {
            crate::events::actor_event(r, &a, "burst", match gas { crate::death_gas_rules::GAS => "Death Gas", "hallucinogenic" => "Hallucinogenic gas", _ => "Caustic gas" }, None, None);
        }
        return Ok(true);
    }
    let scream_radius = crate::screamer_rules::RADIUS;
    if a.abilities.iter().any(|id| id == "enemy:pale:scream")
        && !unspeaking
        && !crate::screamer_schedule::blocked(r, &a)
        && crate::screamer_rules::can_reach_player(r, &a)
        && enemy_spend(r, id, 15.0) {
        crate::animation_enemy::wave(r,&a,"E65",true,Some(scream_radius),false,false);
        let wave_action=crate::events::current_action();
        let multiplier = if a.name.starts_with("Greater ") {
            2.0
        } else {
            1.0
        };

        let ids: Vec<_> = std::iter::once(&r.player)
            .chain(r.actors_at(r.depth))
            .filter(|b| !b.dead.value_or(false) && b.hp > 0.0 && crate::dreamwalking::same_plane(r,&a,b))
            .map(|b| b.id)
            .collect();
        let player = r.player.id;
        let disorient = crate::water_blood::enabled(r);
        let mut scream_duration: f64 = 0.;
        for other in ids {
            let recipient=actor(r,other).unwrap();
            if crate::revision50_nightmares::is_decoy(recipient)
                || crate::revision50_combat::oblivious_blocks(r,recipient,Some(&a)) {continue;}
            let nearby = crate::portals::actor_distance(r, &a, recipient) <= scream_radius;
            let same = if crate::revision50::enabled(r) {!crate::revision50_control_amulets::hostile(r,&a,recipient)}
                else {(other==player||recipient.state=="ally")== (a.state=="ally")};
            let duration = crate::monster_statuses::status_duration(r,recipient,5.0);
            let b = actor_mut_trusted(r, other).unwrap();
            if nearby {
                scream_duration = scream_duration.max(duration);
                if same {
                    b.conditions.insert("screamEmboldened".into(), duration);
                    b.conditions.insert("screamBonus".into(), 5.0 * multiplier);
                    b.conditions
                        .insert("screamPerception".into(), 20.0 * multiplier);
                } else {
                    if disorient {
                        b.conditions.shift_remove("screamWeakened");
                        b.conditions.shift_remove("screamPenalty");
                        b.conditions.insert("disoriented".into(), duration);
                        b.conditions.insert("disorientedPenalty".into(), 5.0 * multiplier);
                    } else {
                        b.conditions.insert("screamWeakened".into(), duration);
                        b.conditions.insert("screamPenalty".into(), 5.0 * multiplier);
                    }
                }
            }
            let show=nearby;
            if same && other != player && b.state != "ally" {
                wake(b, true);
                b.state = "hunting".into();
                b.last_seen = Field::Value(crate::ActorLastSeen { x: a.x, y: a.y });
            }
            let b=b.clone(); if show { crate::animation_enemy::mark(r,&b,"E65",if same {"diamond-warm"}else{"crossed-ring-violet"},crate::events::Stage::Special); }
        }
        crate::screamer_schedule::after_scream(r,id,scream_duration);
        if !crate::events::enabled(r) {crate::events::actor_event(r, &a, "pulse", "Scream", None, None);}
        crate::events::checkpoint_for_action(r,wave_action);
        if vision::visible_actor(r, &a) {
            log(
                r,
                format!(
                    "{} screams; nearby foes {} and its allies converge.",
                    a.name, if disorient { "become disoriented" } else { "weaken" }
                ),
                "enemy",
            );
        } else if crate::portals::actor_distance(r, &a, &r.player) <= scream_radius {
            log(r, if disorient { "An unseen creature screams; you feel disoriented." } else { "An unseen creature screams; you feel weakened." }, "enemy");
        }
        return Ok(true);
    }
    if a.abilities.iter().any(|id| id == "enemy:pale:spit") {
        let possible=crate::projectiles::possible_shot_range(r,&a,&b,12.);
        if possible.is_none_or(|range|range<=std::f64::consts::SQRT_2) {
            return Ok(false);
        }
        if !crate::monster_horn::permitted(r, &a, &b)
            || b.active.iter().any(|id| id == "morae-turning-the-wheel")
        {
            return Ok(true);
        }
        let multiplier = if a.name.starts_with("Greater ") {
            2.0
        } else {
            1.0
        };
        let (fixed, coefficient) = if combat::raw_attack_damage_enabled(r.simulation_revision.value_or(29.)) { (5., 0.5) } else { (10., 1.) };
        let base = (fixed + coefficient * combat::effective_stats(r, &a).offense) * multiplier;
        let landing=crate::projectiles::trace_committed_from_actor(r,&a,b.x,b.y);
    crate::events::tag_path(&a,"E61","glob");
        let range=crate::projectiles::traveled_distance(r,&a,b.x,b.y,&landing);
        if landing.actor_id.is_none() && crate::events::enabled(r) {crate::events::actor_event(r,&a,"projectile","Distant spit",Some(crate::events::EventPoint{x:landing.x,y:landing.y}),None);}
        if let Some(actual)=landing.actor_id.filter(|_|range<=12.) {
            crate::engine::attack_ranged_resolved(r,id,actual,base,range,1.,false)?;
        } else {
            crate::monster_horn::report_cast(r,&a,&b,"Distant Spit");
        }
        actor_mut_trusted(r, id)
            .unwrap()
            .conditions
            .insert("rangedRecovery".into(), 1.0);
        use crate::enemy_traits::{GAS_SHOT_READY, GREATER_GAS_SHOT_COOLDOWN, timed_gas_shot};
        let timed = timed_gas_shot(r, &a);
        if !crate::enemy_traits::suppress_spitter_gas_shot(r, &a)
            && (!timed || (!unspeaking && range <= 12. && r.tick >= condition(&a, GAS_SHOT_READY)))
            && a.abilities.iter().any(|id| id == "enemy:pale:gas-shot")
            && enemy_spend(r, id, 10.0)
        {
            if range>12.{return Ok(true)}
            let i = if r.simulation_revision.value_or(29.)>=36.{landing.y as usize*r.floor().unwrap().width()+landing.x as usize}else{b.y as usize*r.floor().unwrap().width()+b.x as usize};
            crate::environment::add_gas(
                r.floor_mut().unwrap(),
                i,
                "caustic",
                a.conditions.get("monsterGasShotVolume").copied().unwrap_or(100.0 * multiplier),
                id,
            )
            .map_err(crate::engine::EngineError)?;
            if timed {
                let ready_at = r.tick + f64::from(GREATER_GAS_SHOT_COOLDOWN);
                actor_mut_trusted(r, id).unwrap().conditions.insert(GAS_SHOT_READY.into(), ready_at);
            }
            crate::monster_horn::report_cast(r,&a,&b,"Caustic Spit");
            let w=r.floor().unwrap().width();
            crate::events::cue(r,&a,"E62","puff-green",crate::events::Stage::Special,&[crate::events::EventPoint{x:(i%w) as f64,y:(i/w) as f64}]);
        }
        return Ok(true);
    }
    if a.abilities.iter().any(|id| id == "enemy:pale:birth") && !crate::enemy_traits::auto_twins(r, &a) {
        if birthers_require_sight_of_player(r)
            && !(condition(&a, "seesPlayer") > 0. && vision::plausibly_visible_actor(r, &a, &r.player))
        {
            return Ok(false);
        }
        return pale_birth(r, &a, false);
    }
    Ok(a.abilities.iter().any(|id| id == "enemy:beast:rooted"))
}

/// Legacy replays retain their original spawn and RNG history.
pub fn birthers_require_sight_of_player(r: &crate::Run) -> bool {
    r.simulation_revision.value_or(29.) >= 52. && r.vision_birthers_from.as_ref().is_some()
}

/// The caller provides this actor's fresh sight result, not the previous turn's
/// awareness or the player's view. Legacy automatic casts ignore that result.
/// No cooldown or payment when the cast cannot place both children.
pub(crate) fn automatic_birth_twins(r: &mut crate::Run, id: f64, sees_player: bool) -> Result<bool, crate::engine::EngineError> {
    let Some(a) = crate::engine::actor(r, id) else { return Ok(false) };
    if !crate::enemy_traits::auto_twins(r, a)
        || !a.abilities.iter().any(|s| s == "enemy:pale:double-birth")
        || a.dead.value_or(false) || a.hp <= 0. || !crate::enemy_energy::affordable(r, a, 30.)
        || crate::dreamwalking::inert(r, a) || crate::half_here::is_clone(a)
        || r.tick < condition(a, "monsterSummonReadyAt")
        || crate::abilities::unspeak_blocks_cooldowns(r, a)
    {
        return Ok(false);
    }
    if birthers_require_sight_of_player(r)
        && (r.player.dead.value_or(false) || r.player.hp <= 0.
            || !(sees_player
                // Current allies have 0% or 100% awareness, and do not run the
                // hostile detection loop. Query once, only for a ready caster.
                || (a.state == "ally" && vision::detection_chance(r, a, &r.player) > 0.)))
    {
        return Ok(false);
    }
    let a = a.clone();
    crate::dreamwalking::with_actor(r, id, |r| pale_birth(r, &a, true))
}

fn pale_birth(r: &mut crate::Run, a: &Actor, automatic: bool) -> Result<bool, crate::engine::EngineError> {
    use crate::engine::{actor, actor_mut_trusted, enemy_spend, log};
    let id = a.id;
    // Absolute world tick: bonus actions never shorten the birth cooldown.
    // Missing state is immediately ready; legacy replay revisions stay unchanged.
    if r.simulation_revision.value_or(29.0) >= 32.0
        && r.tick < condition(a, "monsterSummonReadyAt")
    {
        return Ok(false);
    }
    let f = r.floor().unwrap();
    let w = f.width();
    let mut cells = Vec::new();
    for dy in -1..=1 {
        for dx in -1..=1 {
            if dx == 0 && dy == 0 {
                continue;
            }
            let (x, y) = (a.x + dx as f64, a.y + dy as f64);
            if x < 0.0
                || y < 0.0
                || x >= w as f64
                || y >= f.height() as f64
                || crate::engine::bulwark_blocks(r, a, x, y)
                || (r.simulation_revision.value_or(29.)>=51. && a.state!="ally"
                    && (crate::revision51_stairs::stair_cell(f,y as usize*w+x as usize) || (r.simulation_revision.value_or(29.)>=52. && crate::borge::reserved_cell(f,y as usize*w+x as usize))))
                || !matches!(
                    f.tiles[y as usize * w + x as usize].as_str(),
                    "floor" | "grass" | "up" | "down"
                )
                || (crate::portals::same_position(r, &r.player, x, y) && crate::dreamwalking::same_plane(r,a,&r.player))
                || r.actors_at(r.depth)
                    .iter()
                    .any(|b| !b.dead.value_or(false) && b.hp > 0.0 && crate::portals::same_position(r, b, x, y) && crate::dreamwalking::same_plane(r,a,b))
            {
                continue;
            }
            if !crate::portals::enabled(r) || !cells.iter().any(|&(cx, cy)| crate::portals::same_cell(f, cx, cy, x, y)) {
                cells.push((x, y));
            }
        }
    }
    if cells.is_empty() || (automatic && cells.len() < 2) {
        return Ok(false);
    }
    let twin_candidate = a.abilities.iter().any(|id| id == "enemy:pale:double-birth")
        && cells.len() >= 2;
    // Mirror enemy_spend's pure eligibility checks before any birth payment.
    let owner = actor(r, crate::half_here::owner_id(r, actor(r, id).unwrap())).unwrap();
    let birth_count = if twin_candidate && crate::enemy_energy::affordable(r, owner, 30.)
        && !crate::abilities::energy_activation_silenced(r, owner) { 2 } else { 1 };
    crate::creature_index::check_next_creature_ids(r, birth_count)
        .map_err(crate::engine::EngineError)?;
    let twins = twin_candidate && enemy_spend(r, id, 30.0);
    if !twins && (automatic || !enemy_spend(r, id, 10.0)) {
        return Ok(false);
    }
    let greater = a.name.starts_with("Greater ");
    let count = if twins { 2 } else { 1 };
    for _ in 0..count {
        let pick = (crate::rng::random(r) * cells.len() as f64).floor() as usize;
        let (x, y) = cells.remove(pick);
        if crate::portals::enabled(r) {
            let f = r.floor().unwrap();
            cells.retain(|&(cx, cy)| !crate::portals::same_cell(f, x, y, cx, cy));
        }
        let role = if greater {
            ["Biter", "Breather", "Spitter", "Birther", "Screamer"]
                [(crate::rng::random(r) * 5.0).floor() as usize]
        } else {
            "Jackal"
        };
        let mut child =
            crate::population::create_actor_revision(&format!("pale:{role}"), r.next_id, x, y, false, r.simulation_revision.value_or(29.0))
                .map_err(crate::engine::EngineError)?;
        r.next_id += 1.0;
        child.born_from_birther = true.into();
        if crate::saidribee_queen::heartless_summons_enabled(r)
            || (r.simulation_revision.value_or(29.0) >= 32.0 && a.heartless.value_or(false)) {
            child.heartless = true.into();
        }
        child.state = if a.state == "ally" {
            "ally"
        } else {
            "wandering"
        }
        .into();
        if !greater {
            child.energy = 100.0;
            child.stats.offense = 4.0;
            child.stats.perception = 25.0;
            child.stats.max_energy = 100.0;
        }
        crate::physical_balance::apply_summoned_actor(
            &mut child, greater, &format!("pale:{role}"), r.simulation_revision.value_or(29.0),
        );
        let context = if greater { "greater-birther" } else { "birther" };
        crate::balance52::apply_new_actor_kind(&mut child, &format!("{context}:pale:{role}"), r.depth, r.simulation_revision.value_or(29.));
        let label = format!(
            "Birth {}",
            child.name.strip_prefix("Pale ").unwrap_or(&child.name)
        );
        if crate::events::enabled(r) {
            crate::animation_enemy::mark(r,&child,if twins {"E64"}else{"E63"},"membrane-ivory",crate::events::Stage::Special);
        }
        crate::enemy_traits::apply_enemy_birth_rules(r, &mut child);
        crate::enemy_energy::initialize(r, &mut child);
        r.actors_at_mut(r.depth).push(child);
        if !crate::events::enabled(r) { crate::events::actor_event(
            r,
            a,
            "summon",
            &label,
            Some(crate::events::EventPoint { x, y }),
            None,
        ); }
    }
    if r.simulation_revision.value_or(29.0) >= 32.0 {
        let turns = if automatic { f64::from(crate::enemy_traits::AUTO_TWINS_COOLDOWN) } else { 10. };
        let ready_at = r.tick + turns;
        actor_mut_trusted(r, id).unwrap().conditions.insert("monsterSummonReadyAt".into(), ready_at);
    }
    if automatic { crate::blood_mist::emit(r, id); }
    r.floor_mut().unwrap().dirty = true;
    if vision::visible_actor(r, a) {
        log(
            r,
            format!(
                "{} births {}.",
                a.name,
                if greater {
                    if twins { "two Pales" } else { "a Pale" }
                } else {
                    if twins { "two Jackals" } else { "a Jackal" }
                }
            ),
            "enemy",
        );
    }
    Ok(true)
}

pub fn recover_ranged(r: &mut Run, id: f64) -> bool {
    let a = crate::engine::actor(r, id).unwrap().clone();
    if condition(&a, "rangedRecovery") <= 0.0 {
        return false;
    }
    crate::engine::actor_mut_trusted(r, id)
        .unwrap()
        .conditions
        .shift_remove("rangedRecovery");
    if id == r.player.id || vision::visible_actor(r, &a) {
        crate::engine::log(
            r,
            format!("{} recovers after its ranged attack.", crate::actor_presentation::name(r, &a)),
            "enemy",
        );
    }
    crate::events::actor_event(r, &a, "status", "Recovering", None, None);
    true
}

pub fn enemy_hit_effects(r: &mut Run, id: f64, target: f64) {
    use crate::engine::{actor, actor_mut_trusted, log};
    let a = actor(r, id).unwrap().clone();
    let b = actor(r, target).unwrap().clone();
    if b.dead.value_or(false) || b.hp <= 0.0 {
        return;
    }
    crate::ichor::siphon_hit(r, id, target);
    let has = |kind: &str| a.abilities.iter().any(|id| id == kind);
    let strength = if has("enemy:beast:venom-strong") {
        4.0
    } else if has("enemy:beast:venom") {
        2.0
    } else if has("enemy:beast:venom-weak") {
        1.0
    } else {
        0.0
    };
    if strength > 0.0 {
        let duration = crate::monster_statuses::status_duration(r, &b, 5.0);
        let key = format!("venom:{}:{}", r.tick + duration, id);
        let stacked = r.simulation_revision.value_or(29.0) >= 52.0;
        let now = r.tick;
        let b = actor_mut_trusted(r, target).unwrap();
        if stacked {
            // O(C) time and O(1) scratch: one additive severity, one refreshed clock.
            let severity = b.conditions.iter().filter(|(k, _)| venom_expiry(k).is_some_and(|expiry| expiry >= now))
                .map(|(_, value)| value.max(0.0)).sum::<f64>();
            b.conditions.retain(|k, _| !k.starts_with("venom:"));
            b.conditions.insert(key, severity + strength);
        } else {
            *b.conditions.entry(key).or_insert(0.0) += strength;
        }
        b.conditions.insert("envenomed".into(), duration);
        let b = b.clone();
        if id == r.player.id
            || target == r.player.id
            || vision::visible_actor(r, &a)
            || vision::visible_actor(r, &b)
        {
            let subject = if id == r.player.id {
                "You"
            } else if vision::visible_actor(r, &a) {
                crate::actor_presentation::name(r, &a)
            } else {
                "Something unseen"
            };
            log(
                r,
                format!(
                    "{subject} injects {} with accumulating venom.",
                    if target == r.player.id {
                        "you"
                    } else {
                        "its prey"
                    }
                ),
                if id == r.player.id { "player" } else { "enemy" },
            );
        }
        crate::events::actor_event(r, &a, "status", "Envenomed", Some((&b).into()), None);
    }
}
fn venom_expiry(key: &str) -> Option<f64> {
    key.strip_prefix("venom:")?.split(':').next()?.parse::<f64>().ok().filter(|n| n.is_finite())
}

/// R52 saves retain the existing key format. Older multi-bucket R52 states migrate
/// lazily to one severity and the latest expiry, without resetting their clock.
/// O(C) time, O(1) scratch besides the replacement key.
fn consolidate_venom(r: &mut Run, id: f64) {
    let now = r.tick;
    let a = crate::engine::actor_mut_trusted(r, id).unwrap();
    let mut severity = 0.0;
    let mut latest: Option<(f64, String)> = None;
    for (key, value) in &a.conditions {
        if let Some(expiry) = venom_expiry(key).filter(|expiry| *expiry >= now) {
            severity += value.max(0.0);
            if latest.as_ref().is_none_or(|(old, _)| expiry > *old) {
                latest = Some((expiry, key.clone()));
            }
        }
    }
    a.conditions.retain(|key, _| !key.starts_with("venom:"));
    if let Some((_, key)) = latest.filter(|_| severity > 0.0) {
        a.conditions.insert(key, severity);
    }
}

pub fn enemy_turn_effects(r: &mut Run, id: f64) -> Result<(), crate::engine::EngineError> {
    if r.simulation_revision.value_or(29.0) >= 52.0 { consolidate_venom(r, id); }
    let keys: Vec<_> = crate::engine::actor(r, id)
        .unwrap()
        .conditions
        .iter()
        .filter(|(k, _)| k.starts_with("venom:"))
        .map(|(k, v)| (k.clone(), *v))
        .collect();
    let mut remaining: f64 = 0.0;
    for (key, value) in keys {
        let parts: Vec<_> = key.split(':').collect();
        let expiry = parts
            .get(1)
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(f64::NAN);
        let source = parts
            .get(2)
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(f64::NAN);
        if expiry < r.tick {
            crate::engine::actor_any_mut(r, id)
                .unwrap()
                .conditions
                .shift_remove(&key);
            continue;
        }
        let source = if source == r.player.id || r.actors_at(r.depth).iter().any(|a| a.id == source)
        {
            Some(source)
        } else {
            None
        };
        if crate::engine::actor_any(r, id).is_some_and(|a| !a.dead.value_or(false)) {
            crate::engine::damage_environment(r, id, value, source, "venom", false)?;
        }
        if crate::engine::actor_any(r, id).is_none() {
            return Ok(());
        }
        remaining = remaining.max(expiry - r.tick);
        if expiry <= r.tick {
            crate::engine::actor_any_mut(r, id)
                .unwrap()
                .conditions
                .shift_remove(&key);
        }
    }
    let a = crate::engine::actor_any_mut(r, id).unwrap();
    if remaining != 0.0 {
        a.conditions.insert("envenomed".into(), remaining);
    } else {
        a.conditions.shift_remove("envenomed");
    }
    crate::monster_grab::tick_actor(r, id);
    crate::monster_horn::tick_actor(r, id);
    Ok(())
}

#[cfg(test)]
mod pale_gasser_tests {
    use super::*;
    use crate::engine::actor;

    #[test]
    fn pale_gasser_exhalation_waits_eight_ticks_without_spending_energy() {
        let mut r: crate::Run = serde_json::from_str(
            include_str!("../../../fixtures/avatar-room-v1.json"),
        ).unwrap();
        r.simulation_revision = 52.0.into();
        r.apollyon_route_birth = true.into();
        r.enemy_energy_v1 = true.into();
        r.hemomancer_split_birth = true.into();
        r.gasser_cooldown_birth = true.into();
        r.child_ruin_birth = true.into();
        r.pale_spitter_plain_birth = true.into();
        r.screamer_twenty_birth = true.into();
        r.birther_twins_birth = true.into();
        r.zillennia_ruin_birth = true.into();
        r.witch_cooldowns_birth = true.into();
        r.long_enemy_casts_birth = true.into();
        r.bombardier_cooldown_birth = true.into();
        r.greater_chomper_plain_birth = true.into();
        r.greater_spitter_cooldown_birth = true.into();
        r.death_gas_rules_from = 0usize.into();
        r.player.x = 15.;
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
        let target = r.player.id;
        let t = r.tick;
        let key = crate::enemy_traits::FORCEFUL_EXHALATION_READY;

        for (species, timed_greater, expected) in [
            ("pale:Breather", false, Some(8)),
            ("pale:Greater Breather", false, None),
            ("pale:Greater Breather", true, Some(8)),
        ] {
            if timed_greater { r.greater_gasser_cooldown_birth = true.into(); }
            let mut a = crate::population::create_actor_revision(species, 900., 10., 10., false, 52.).unwrap();
            a.state = "hunting".into();
            a.energy = 50.;
            assert_eq!(crate::enemy_traits::forceful_exhalation_cooldown(&r, &a), expected);
            let mut old = r.clone();
            old.gasser_cooldown_birth = crate::Field::Missing;
            assert_eq!(crate::enemy_traits::forceful_exhalation_cooldown(&old, &a), None);
            r.tick = t;
            r.actors_at_mut(d).clear();
            r.actors_at_mut(d).push(a);
            assert!(enemy_action_options(&mut r, 900., target, false).unwrap());
            let caster = actor(&r, 900.).unwrap();
            assert_eq!(caster.energy, 40.);
            assert!(caster.abilities.iter().any(|s| s == "enemy:pale:breath"));
            if timed_greater {
                let cell = 10 * r.floor().unwrap().width() + 10;
                assert!(crate::animation_enemy::gas_cell(&r, cell).1 > 0.);
                assert_eq!(crate::environment::breather_gas(&r, caster), crate::death_gas_rules::GAS);
            }
            if expected.is_some() {
                assert_eq!(condition(caster, key), t + 8.);
                r.tick = t + 7.;
                assert!(!enemy_action_options(&mut r, 900., target, false).unwrap());
                assert_eq!(actor(&r, 900.).unwrap().energy, 40.);
                r.tick = t + 8.;
                assert!(enemy_action_options(&mut r, 900., target, false).unwrap());
                let caster = actor(&r, 900.).unwrap();
                assert_eq!(caster.energy, 30.);
                assert_eq!(condition(caster, key), t + 16.);
            } else {
                assert_eq!(condition(caster, key), 0.);
                r.tick = t + 1.;
                assert!(enemy_action_options(&mut r, 900., target, false).unwrap());
                assert_eq!(actor(&r, 900.).unwrap().energy, 30.);
            }
        }
    }
}

#[cfg(test)]
#[test]
fn plain_spitter_keeps_free_spit_and_recovery_but_not_paid_gas() {
    use crate::engine::actor;
    let mut r: crate::Run = serde_json::from_str(
        include_str!("../../../fixtures/avatar-room-v1.json"),
    ).unwrap();
    r.simulation_revision = 52.0.into();
    r.apollyon_route_birth = true.into();
    r.enemy_energy_v1 = true.into();
    r.hemomancer_split_birth = true.into();
    r.gasser_cooldown_birth = true.into();
    r.child_ruin_birth = true.into();
    r.pale_spitter_plain_birth = true.into();
    r.screamer_twenty_birth = true.into();
    r.birther_twins_birth = true.into();
    r.zillennia_ruin_birth = true.into();
    r.witch_cooldowns_birth = true.into();
    r.long_enemy_casts_birth = true.into();
    r.bombardier_cooldown_birth = true.into();
    r.greater_chomper_plain_birth = true.into();
    r.tick = 100.;
    r.player.hp = 10_000.;
    r.player.max_hp = 10_000.;
    r.player.x = 15.;
    r.player.y = 10.;
    r.player.conditions.clear();
    let f = r.floor_mut().unwrap();
    f.tiles.fill("floor".into());
    f.lights.fill(100.);
    f.doors = crate::Field::Missing;
    f.portals = crate::Field::Missing;
    f.non_euclidean = crate::Field::Missing;
    let cell = 10 * f.width() + 15;
    let d = r.depth;
    r.actors_at_mut(d).clear();
    let p = r.player.id;
    for (species, current, gas, timed) in [
        ("pale:Spitter", true, false, false),
        ("pale:Spitter", false, true, false),
        ("pale:Greater Spitter", true, true, false),
        ("pale:Greater Spitter", true, true, true),
    ] {
        let mut run = r.clone();
        if timed { run.greater_spitter_cooldown_birth = true.into(); }
        if !current { run.pale_spitter_plain_birth = crate::Field::Missing; }
        let mut a = crate::population::create_actor_revision(species, 900., 10., 10., false, 52.).unwrap();
        a.state = "hunting".into();
        a.energy = 50.;
        crate::enemy_traits::apply_enemy_birth_rules(&run, &mut a);
        assert!(crate::enemy_traits::has_enemy_ability(&a, "enemy:pale:spit"));
        assert!(crate::enemy_traits::has_enemy_ability(&a, "enemy:pale:gas-immunity"));
        assert_eq!(crate::enemy_traits::has_enemy_ability(&a, "enemy:pale:gas-shot"), gas);
        run.actors_at_mut(d).push(a);
        assert!(enemy_action_options(&mut run, 900., p, false).unwrap());
        let a = actor(&run, 900.).unwrap();
        assert_eq!(condition(a, "rangedRecovery"), 1.);
        assert_eq!(a.energy, if gas { 40. } else { 50. });
        assert_eq!(crate::animation_enemy::gas_cell(&run, cell).0, if gas { Some("caustic") } else { None });

        use crate::enemy_traits::GAS_SHOT_READY;
        assert_eq!(condition(a, GAS_SHOT_READY), if timed { 110. } else { 0. });
        if timed {
            for (tick, x, expected_energy, expected_gas) in [
                (109., 16., 40., None),
                (110., 17., 30., Some("caustic")),
            ] {
                run.tick = tick;
                run.player.x = x;
                assert!(recover_ranged(&mut run, 900.));
                assert!(enemy_action_options(&mut run, 900., p, false).unwrap());
                let a = actor(&run, 900.).unwrap();
                assert_eq!(condition(a, "rangedRecovery"), 1., "free spit still takes a recovery action");
                assert_eq!(a.energy, expected_energy);
                assert_eq!(crate::animation_enemy::gas_cell(&run, cell - 15 + x as usize).0, expected_gas);
            }
            assert_eq!(condition(actor(&run, 900.).unwrap(), GAS_SHOT_READY), 120.);
        }
    }
}

#[cfg(test)]
#[test]
fn pale_birther_automatically_births_twins_with_mist_and_never_falls_back() {
    for kind in ["pale:Birther", "pale:Greater Birther"] {
        check_automatic_twins(kind);
    }
}

#[cfg(test)]
fn check_automatic_twins(kind: &str) {
    use crate::engine::{actor, actor_mut_trusted};
    let mut r = crate::startup::create_avatar_run("0-5-11:birther-twins").unwrap();
    r.vision_birthers_from = crate::Field::Missing;
    r.no_enemy_energy_birth = crate::Field::Missing;
    r.offers.clear();
    r.player.x = 40.; r.player.y = 20.;
    r.player.conditions.clear();
    let f = r.floor_mut().unwrap();
    f.tiles.fill("floor".into());
    f.environment = crate::Field::Missing;
    f.doors = crate::Field::Missing;
    f.portals = crate::Field::Missing;
    f.non_euclidean = crate::Field::Missing;
    let w = f.width();
    let d = r.depth;
    r.actors_at_mut(d).clear();
    let id = r.next_id;
    r.next_id += 1.;
    let mut a = crate::population::create_actor_revision(kind, id, 10., 10., false, 52.).unwrap();
    a.state = "sleeping".into();
    a.energy = 10.;
    crate::enemy_traits::apply_enemy_birth_rules(&r, &mut a);
    assert!(!crate::enemy_traits::has_enemy_ability(&a, "enemy:pale:birth"));
    assert!(crate::enemy_traits::has_enemy_ability(&a, "enemy:pale:double-birth"));
    r.actors_at_mut(d).push(a);
    assert!(!automatic_birth_twins(&mut r, id, false).unwrap());
    assert_eq!(actor(&r, id).unwrap().energy, 10.);
    assert_eq!(r.actors_at(d).len(), 1);
    actor_mut_trusted(&mut r, id).unwrap().energy = 50.;
    for y in 9..=11 { for x in 9..=11 {
        if (x,y) != (10,10) { r.floor_mut().unwrap().tiles[y*w+x] = "wall".into(); }
    }}
    r.floor_mut().unwrap().tiles[10*w+11] = "floor".into();
    assert!(!automatic_birth_twins(&mut r, id, false).unwrap());
    assert_eq!(actor(&r, id).unwrap().energy, 50.);
    r.floor_mut().unwrap().tiles[10*w+9] = "floor".into();
    let mut legacy = r.clone();
    let greater = kind == "pale:Greater Birther";
    if greater { legacy.greater_birther_twins_birth = crate::Field::Missing; }
    else { legacy.birther_twins_birth = crate::Field::Missing; }
    assert!(!automatic_birth_twins(&mut legacy, id, false).unwrap());

    // Historical replays cast while sleeping, far outside target sight.
    assert!(crate::engine::dispatch(&mut r, &crate::Command::Wait).unwrap().took_turn);
    let t = r.tick;
    assert_eq!(r.actors_at(d).len(), 3);
    let birth = actor(&r, id).unwrap();
    assert!(birth.energy >= 20. && birth.energy < 25.);
    assert_eq!(condition(birth, "monsterSummonReadyAt"), t + 30.);
    assert_eq!(crate::animation_enemy::gas_cell(&r, 10*w+10).0, Some("bloodMist"));
    let kids: &[_] = if greater {
        &["Pale Biter", "Pale Breather", "Pale Spitter", "Pale Birther", "Pale Screamer"]
    } else { &["Pale Jackal"] };
    for child in r.actors_at(d).iter().filter(|a| a.id != id) {
        let name = crate::revision50_creature_identity::legacy_name(crate::enemy_traits::base_name(&child.name));
        assert!(kids.contains(&name) && child.born_from_birther.value_or(false), "{kind} produced {name}");
        assert!(child.heartless.value_or(false), "{kind} produced a heart-bearing {name}");
    }

    r.actors_at_mut(d).retain(|a| a.id == id);
    actor_mut_trusted(&mut r, id).unwrap().energy = 50.;
    r.tick = t + 29.;
    assert!(!automatic_birth_twins(&mut r, id, false).unwrap());
    r.tick = t + 30.;
    assert!(automatic_birth_twins(&mut r, id, false).unwrap());
    assert_eq!(actor(&r, id).unwrap().energy, 20.);
    assert_eq!(r.actors_at(d).len(), 3);
}

#[cfg(test)]
#[test]
fn pale_birthers_use_fresh_sight_of_player_not_player_sight() {
    use crate::engine::{actor, actor_mut_trusted};
    for kind in ["pale:Birther", "pale:Greater Birther"] {
        let mut r = crate::startup::create_avatar_run("0-5-11:sighted-birthers").unwrap();
        r.vision_birthers_from = 0usize.into();
        r.offers.clear();
        r.player.x = 14.;
        r.player.y = 10.;
        r.player.hp = 1000.;
        r.player.max_hp = 1000.;
        r.player.base_max_hp = 1000.0.into();
        r.player.conditions.clear();
        r.player.abilities.clear();
        r.player.active.clear();
        let f = r.floor_mut().unwrap();
        f.tiles.fill("floor".into());
        f.lights.fill(100.);
        f.light_sources = crate::Field::Missing;
        f.environment = crate::Field::Missing;
        f.doors = crate::Field::Missing;
        f.portals = crate::Field::Missing;
        f.non_euclidean = crate::Field::Missing;
        let w = f.width();
        let d = r.depth;
        let id = r.next_id;
        r.next_id += 1.;
        let mut a = crate::population::create_actor_revision(kind, id, 10., 10., false, 52.).unwrap();
        a.state = "hunting".into();
        a.conditions.insert("targetId".into(), r.player.id);
        a.conditions.insert("seesPlayer".into(), 1.); // Stale sight must not admit a birth.
        crate::enemy_traits::apply_enemy_birth_rules(&r, &mut a);
        crate::enemy_energy::initialize(&r, &mut a);
        *r.actors_at_mut(d) = vec![a];
        let before_rng = r.rng;
        let before_id = r.next_id;
        assert!(!automatic_birth_twins(&mut r, id, false).unwrap());
        assert_eq!((r.rng, r.next_id), (before_rng, before_id));

        let mut wall = r.clone();
        wall.floor_mut().unwrap().tiles[10*w+12] = "wall".into();
        assert_eq!(vision::detection_chance(&wall, actor(&wall,id).unwrap(), &wall.player), 0.);
        assert!(crate::engine::dispatch(&mut wall, &crate::Command::Wait).unwrap().took_turn);
        assert_eq!(wall.actors_at(d).len(), 1, "{kind} through a wall");
        assert_eq!(condition(actor(&wall,id).unwrap(), "monsterSummonReadyAt"), 0.);

        let mut invisible = r.clone();
        invisible.player.conditions.insert("invisible".into(), 5.);
        assert!(vision::visible_actor(&invisible, actor(&invisible, id).unwrap()));
        assert_eq!(vision::detection_chance(&invisible, actor(&invisible,id).unwrap(), &invisible.player), 0.);
        assert!(crate::engine::dispatch(&mut invisible, &crate::Command::Wait).unwrap().took_turn);
        assert_eq!(invisible.actors_at(d).len(), 1, "{kind} against an invisible player");
        assert_eq!(condition(actor(&invisible,id).unwrap(), "monsterSummonReadyAt"), 0.);

        let mut distant = r.clone();
        (distant.player.x, distant.player.y) = (50., 20.);
        distant.floor_mut().unwrap().lights.fill(-100.);
        assert_eq!(vision::detection_chance(&distant, actor(&distant,id).unwrap(), &distant.player), 0.);
        assert!(crate::engine::dispatch(&mut distant, &crate::Command::Wait).unwrap().took_turn);
        assert_eq!(distant.actors_at(d).len(), 1, "{kind} against a distant player in darkness");
        assert_eq!(condition(actor(&distant,id).unwrap(), "monsterSummonReadyAt"), 0.);

        let mut allied = r.clone();
        actor_mut_trusted(&mut allied, id).unwrap().state = "ally".into();
        let mut allied_blind = allied.clone();
        allied_blind.player.conditions.insert("invisible".into(), 5.);
        assert!(crate::engine::dispatch(&mut allied_blind, &crate::Command::Wait).unwrap().took_turn);
        assert_eq!(allied_blind.actors_at(d).len(), 1, "{kind} ally without sight");
        assert_eq!(condition(actor(&allied_blind,id).unwrap(), "monsterSummonReadyAt"), 0.);
        assert!(crate::engine::dispatch(&mut allied, &crate::Command::Wait).unwrap().took_turn);
        assert_eq!(allied.actors_at(d).len(), 3, "{kind} ally with sight");
        assert!(allied.actors_at(d).iter().all(|a| a.state == "ally"));

        // A Birther can spot the player even while it is itself invisible.
        actor_mut_trusted(&mut r,id).unwrap().conditions.insert("invisible".into(), 5.);
        assert!(!vision::visible_actor(&r, actor(&r, id).unwrap()));
        assert_eq!(vision::detection_chance(&r, actor(&r,id).unwrap(), &r.player), 100.);
        assert!(crate::engine::dispatch(&mut r, &crate::Command::Wait).unwrap().took_turn);
        assert_eq!(r.actors_at(d).len(), 3);
        assert!(r.actors_at(d).iter().filter(|a| a.id != id).all(|a| a.heartless.value_or(false)));
        assert_eq!(condition(actor(&r,id).unwrap(), "monsterSummonReadyAt"), r.tick + 30.);
        assert_eq!(crate::animation_enemy::gas_cell(&r, 10*w+10).0, Some("bloodMist"));
        assert!(!automatic_birth_twins(&mut r, id, true).unwrap());
    }
}
