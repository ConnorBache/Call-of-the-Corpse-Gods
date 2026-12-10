//! Birth-versioned loot and permanent potion choices.
use crate::{Command, Field, Item, Run, engine::{EngineError, log}};
pub const POWER: &str = "power";
pub const MAGICK: &str = "magick";

/// Four early +1 hearts formerly granted +8 effective points in Fast mode.
/// +6 Accuracy is +40% expected hits below the cap; +8 Damage is +42.3%
/// pre-armor starting melee damage (18.9 baseline).
const BASE_POWER_CHOICES: &[(&str, &str, f64)] = &[
    ("offense", "Damage", 8.),
    ("accuracy", "Accuracy", 6.),
    ("dodge", "Dodge", 8.),
    ("maxHp", "Max HP", 42.),
    ("dr", "Damage Reduction", 3.),
    ("perception", "Perception", 40.),
    ("maxEnergy", "Max Energy", 40.),
];
pub fn current(r: &Run) -> bool {
    r.simulation_revision.value_or(29.) >= 52. && r.loot_redesign_birth == Field::Value(true)
}
/// The newest Potion of Power balance retains the original tradeoff ratios.
pub(crate) fn small_power_potions_enabled(r: &Run) -> bool {
    current(r) && r.small_power_potions_birth == Field::Value(true)
}

pub(crate) const POWER_ACCURACY_FRACTION: &str = "powerPotionFraction:accuracy";
pub(crate) const POWER_DR_FRACTION: &str = "powerPotionFraction:dr";
pub(crate) const POWER_HP_FRACTION: &str = "powerPotionFraction:maxHp";

pub(crate) fn power_fraction_key(key: &str) -> bool {
    matches!(key, POWER_ACCURACY_FRACTION | POWER_DR_FRACTION | POWER_HP_FRACTION)
}
fn granted_fraction_key(stat: &str) -> Option<&'static str> {
    match stat {
        "accuracy" => Some(POWER_ACCURACY_FRACTION),
        "dr" => Some(POWER_DR_FRACTION),
        "maxHp" => Some(POWER_HP_FRACTION),
        _ => None,
    }
}
/// Use the same amounts for preview and dispatch. Existing runs retain their birth balance.
pub fn power_choices(r: &Run) -> impl Iterator<Item = (&'static str, &'static str, f64)> {
    let multiplier = if small_power_potions_enabled(r) { 0.75 }
        else if r.strong_power_potions_birth == Field::Value(true) { 3. }
        else { 1. };
    scaled_power_choices(multiplier, whole_power_potions_enabled(r))
}
pub(crate) fn whole_power_choices() -> impl Iterator<Item = (&'static str, &'static str, f64)> {
    scaled_power_choices(0.75, true)
}
fn scaled_power_choices(multiplier: f64, whole: bool) -> impl Iterator<Item = (&'static str, &'static str, f64)> {
    BASE_POWER_CHOICES.iter()
        .filter(move |&&(key, _, _)| !whole || key != "perception")
        .map(move |&(key, label, base)| {
            let gain = base * multiplier;
            (key, label, if whole { gain.round() } else { gain })
        })
}
pub(crate) fn whole_power_potions_enabled(r: &Run) -> bool {
    small_power_potions_enabled(r) && r.whole_power_potions_birth == Field::Value(true)
}
pub(crate) fn validate(r: &Run) -> Result<(), String> {
    if !r.loot_redesign_birth.is_missing() && (!current(r) || !crate::fast_mode::compressed(r)) {
        return Err("Invalid loot redesign birth policy".into());
    }
    if !r.strong_power_potions_birth.is_missing()
        && !(current(r) && r.strong_power_potions_birth == Field::Value(true)) {
        return Err("Invalid strong Power potion birth policy".into());
    }
    if !r.whole_power_potions_birth.is_missing() && !whole_power_potions_enabled(r) {
        return Err("Invalid whole Power potion birth policy".into());
    }
    if !r.small_power_potions_birth.is_missing() && !small_power_potions_enabled(r) {
        return Err("Invalid small Power potion birth policy".into());
    }
    Ok(())
}
pub fn choice_potion(i: &Item) -> Option<&str> {
    if i.kind != "potion" { return None; }
    i.effect.as_ref().map(String::as_str).filter(|s| matches!(*s, POWER | MAGICK))
}
pub fn amulet_upgradeable(r: &Run, i: &Item) -> bool {
    current(r) && crate::revision52_amulet_tiers::can_upgrade(r, i)
}
fn potion_index(r: &Run, id: f64, effect: &str) -> Option<usize> {
    r.inventory.iter().position(|i| i.id == id && choice_potion(i) == Some(effect)
        && !i.diluted.value_or(false) && crate::inventory::quantity(i) >= 1.)
}
/// Read-only admission before action clocks or projectile RNG run.
pub(crate) fn blocker(r: &Run, c: &Command) -> Option<&'static str> {
    match c {
        Command::DrinkPower { id, stat } => {
            (!current(r) || potion_index(r, *id, POWER).is_none()
                || !power_choices(r).any(|(key, _, _)| key == stat))
                .then_some("Choose a stat for a carried Potion of Power.")
        }
        Command::DrinkMagick { id, amulet } => {
            (!current(r) || potion_index(r, *id, MAGICK).is_none()
                || !r.inventory.iter().any(|i| i.id == *amulet && amulet_upgradeable(r, i)))
                .then_some("Choose a carried amulet that can still be upgraded.")
        }
        Command::Use { id } if r.inventory.iter().any(|i| i.id == *id && choice_potion(i).is_some()) =>
            Some("Choose what the potion will improve."),
        Command::Throw { id, .. } if r.inventory.iter().any(|i| i.id == *id && choice_potion(i).is_some()) =>
            Some("This potion can only be drunk."),
        _ => None,
    }
}
pub(crate) fn drink(r: &mut Run, c: &Command) -> Result<Option<bool>, EngineError> {
    if blocker(r,c).is_some() { return Ok(Some(false)); }
    match c {
        Command::DrinkPower { id, stat } => {
            let index = potion_index(r, *id, POWER).expect("admitted Power potion");
            let (key, label, gain) = power_choices(r).find(|(key, _, _)| *key == stat)
                .expect("admitted Power stat");
            crate::combat::add_stat(&mut r.player.stats, key, gain);
            if small_power_potions_enabled(r) && !whole_power_potions_enabled(r) {
                if let Some(fraction_key) = granted_fraction_key(key) {
                    *r.player.conditions.entry(fraction_key.into()).or_default() += gain.fract();
                }
            }
            crate::inventory::take_one(r, index);
            if key == "maxHp" { crate::equipment::sync_health(r, false); }
            crate::half_here::sync(r);
            log(r, format!("You drink a Potion of Power. +{gain} {label}."), "player");
            Ok(Some(true))
        }
        Command::DrinkMagick { id, amulet } => {
            let index = potion_index(r, *id, MAGICK).expect("admitted Magick potion");
            let Some(_) = crate::revision52_amulet_tiers::upgrade(r, *amulet).map_err(EngineError)?
                else { return Ok(Some(false)); };
            // This shares the unpublished amulet command boundary. Older
            // replay prefixes still upgrade without affecting reserve charge.
            if crate::revision52_amulet_tiers::alternating(r) {
                let item = r.inventory.iter_mut().find(|i| i.id == *amulet).expect("amulet upgraded in place");
                if item.amulet_state.is_missing() {
                    crate::revision50_amulets::initialize_item_with_policy(item, 52., true)
                        .map_err(|e| EngineError(format!("Cannot refill Magick reserve: {e:?}")))?;
                } else {
                    let capacity = crate::revision52_amulet_tiers::reserve_capacity(item, 52., true);
                    let reserve = item.amulet_state.as_mut().ok_or_else(|| EngineError("Missing Magick reserve".into()))?;
                    reserve.energy = capacity;
                }
            }
            let item = r.inventory.iter().find(|i| i.id == *amulet).expect("amulet upgraded in place");
            let name = crate::revision50_item_knowledge::display_name(r, item);
            crate::inventory::take_one(r, index);
            log(r, format!("You drink a Potion of Magick. You engrave {name}."), "player");
            Ok(Some(true))
        }
        _ => Ok(None),
    }
}
pub(crate) fn heart_payload(r: &Run, item: &mut Item) {
    if !current(r) || item.kind != "heart" { return; }
    item.bonus = Field::Missing;
    let b = item.exp.value_or(0.);
    let e = item.energy.value_or(0.);
    item.effect = format!("{b} blessings. Restores {e} energy.").into();
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run() -> Run {
        let mut r = crate::startup::create_avatar_run("0-5-11:loot-redesign-live-test").unwrap();
        r.actors_at_mut(r.depth).clear();
        r.offers.clear();
        r
    }
    fn potion(r: &mut Run, effect: &str) -> f64 {
        let id = r.next_id;
        r.next_id += 1.;
        r.inventory.push(Item { id, kind: "potion".into(), name: crate::revision50_item_knowledge::potion_name(effect).unwrap().into(),
            effect: effect.to_string().into(), glyph: "!".into(), identified: true.into(),
            quantity: 2.0.into(), ..Default::default() });
        id
    }
    #[test]
    fn loot_redesign_legacy_power_requires_a_choice_and_keeps_baseline_amounts() {
        let mut r = run();
        r.strong_power_potions_birth = Field::Missing;
        r.small_power_potions_birth = Field::Missing;
        r.whole_power_potions_birth = Field::Missing;
        r.power_rings_birth = Field::Missing;
        let id = potion(&mut r, POWER);
        let (tick, rng) = (r.tick,r.rng);
        for c in [Command::Use{id}, Command::Throw{id,x:r.player.x,y:r.player.y},
            Command::DrinkPower{id,stat:"reactions".into()}] {
            assert!(!crate::engine::dispatch(&mut r,&c).unwrap().took_turn);
            assert_eq!((r.tick,r.rng),(tick,rng));
        }
        let offense = r.player.stats.offense;
        let accuracy = r.player.stats.accuracy;
        let damage = crate::revision50_player_attack::base(&r);
        let out = crate::engine::dispatch(&mut r,&Command::DrinkPower{id,stat:"offense".into()}).unwrap();
        assert!(out.took_turn && out.used_item);
        assert_eq!(r.player.stats.offense, offense+8.);
        assert_eq!(crate::inventory::quantity(r.inventory.iter().find(|i|i.id==id).unwrap()),1.);
        let new_damage = crate::revision50_player_attack::base(&r);
        assert!(crate::engine::dispatch(&mut r,&Command::DrinkPower{id,stat:"accuracy".into()}).unwrap().used_item);
        assert!(!r.inventory.iter().any(|i|i.id==id));
        assert_eq!(r.player.stats.accuracy,accuracy+6.);
        let a = crate::combat::hit_chance_for_run(&r,accuracy,15.,0.);
        let b = crate::combat::hit_chance_for_run(&r,accuracy+6.,15.,0.);
        assert!((new_damage/damage-b/a).abs()<0.03);
    }
    #[test]
    fn loot_redesign_power_whole_choices_match_dispatch_and_reject_perception() {
        let mut r = run();
        let expected = [
            ("offense", "Damage", 6.), ("accuracy", "Accuracy", 5.),
            ("dodge", "Dodge", 6.), ("maxHp", "Max HP", 32.),
            ("dr", "Damage Reduction", 2.), ("maxEnergy", "Max Energy", 30.),
        ];
        assert_eq!(power_choices(&r).collect::<Vec<_>>(), expected);
        let id = potion(&mut r, POWER);
        let before = (r.tick, r.rng, r.player.stats.clone(), r.inventory.clone());
        let out = crate::engine::dispatch(&mut r, &Command::DrinkPower{id, stat:"perception".into()}).unwrap();
        assert!(!out.took_turn && !out.used_item);
        assert_eq!((r.tick, r.rng, r.player.stats.clone(), r.inventory.clone()), before);
        for (key, label, gain) in expected {
            let mut r = r.clone();
            let mut stats = r.player.stats.clone();
            let max_hp = r.player.max_hp;
            crate::combat::add_stat(&mut stats, key, gain);
            let out = crate::engine::dispatch(&mut r,&Command::DrinkPower{id, stat:key.into()}).unwrap();
            assert!(out.took_turn && out.used_item, "{key}");
            assert_eq!(r.player.stats, stats, "{key}");
            if key == "maxHp" { assert_eq!(r.player.max_hp, max_hp + gain); }
            assert!(r.log.iter().any(|s|s == &format!("You drink a Potion of Power. +{gain} {label}.")));
        }
    }

    #[test]
    fn loot_redesign_power_legacy_triple_choices_still_apply() {
        let mut r = run();
        r.small_power_potions_birth = Field::Missing;
        r.whole_power_potions_birth = Field::Missing;
        r.power_rings_birth = Field::Missing;
        assert_eq!(r.strong_power_potions_birth, Field::Value(true));
        for (key, label, gain) in [
            ("offense", "Damage", 24.), ("accuracy", "Accuracy", 18.),
            ("dodge", "Dodge", 24.), ("maxHp", "Max HP", 126.),
            ("dr", "Damage Reduction", 9.), ("perception", "Perception", 120.),
            ("maxEnergy", "Max Energy", 120.),
        ] {
            let mut r = r.clone();
            let id = potion(&mut r, POWER);
            let mut expected = r.player.stats.clone();
            crate::combat::add_stat(&mut expected, key, gain);
            let out = crate::engine::dispatch(&mut r,&Command::DrinkPower{id,stat:key.into()}).unwrap();
            assert!(out.took_turn && out.used_item);
            assert_eq!(r.player.stats, expected, "{key}");
            assert!(r.log.iter().any(|s|s == &format!("You drink a Potion of Power. +{gain} {label}.")));
        }
    }
    #[test]
    fn loot_redesign_power_applies_exact_effective_stats_and_stacks_across_a_save() {
        let mut r = run();
        r.whole_power_potions_birth = Field::Missing;
        r.power_rings_birth = Field::Missing;
        assert_eq!(r.small_power_potions_birth, Field::Value(true));
        let stat = |s: &crate::Stats, key: &str| match key {
            "offense" => s.offense,
            "accuracy" => s.accuracy,
            "dodge" => s.dodge,
            "maxHp" => s.max_hp.value_or(0.),
            "dr" => s.dr,
            "perception" => s.perception,
            "maxEnergy" => s.max_energy,
            _ => panic!("unexpected power option {key}"),
        };
        for (key, label, gain) in [
            ("offense", "Damage", 6.), ("accuracy", "Accuracy", 4.5),
            ("dodge", "Dodge", 6.), ("maxHp", "Max HP", 31.5),
            ("dr", "Damage Reduction", 2.25), ("perception", "Perception", 30.),
            ("maxEnergy", "Max Energy", 30.),
        ] {
            let mut r = r.clone();
            // A pre-existing raw fraction still follows ordinary rounding.
            if key == "accuracy" { r.player.stats.accuracy += 0.25; }
            crate::equipment::sync_health(&mut r, false);
            let id = potion(&mut r, POWER);
            let raw = stat(&r.player.stats, key);
            let effective = stat(&crate::combat::effective_stats(&r, &r.player), key);
            let max_hp = r.player.max_hp;
            let damage = crate::revision50_player_attack::base(&r);
            let command = Command::DrinkPower { id, stat: key.into() };
            let result = crate::engine::dispatch(&mut r, &command).unwrap();
            assert!(result.took_turn && result.used_item);
            assert_eq!(stat(&r.player.stats, key), raw + gain, "{key}");
            assert_eq!(stat(&crate::combat::effective_stats(&r, &r.player), key), effective + gain, "{key}");
            if key == "maxHp" { assert_eq!(r.player.max_hp, max_hp + gain); }
            if key == "offense" { assert!((crate::revision50_player_attack::base(&r) - damage - gain).abs() < 1e-9); }
            assert!(r.log.iter().any(|s|s == &format!("You drink a Potion of Power. +{gain} {label}.")));

            let mut r = crate::storage::deserialize(&crate::storage::serialize(&r).unwrap()).unwrap();
            crate::abilities::clear_status_conditions(&mut r.player);
            assert!(crate::engine::dispatch(&mut r, &Command::Wait).unwrap().took_turn);
            assert!(crate::engine::dispatch(&mut r, &command).unwrap().used_item);
            assert_eq!(stat(&crate::combat::effective_stats(&r, &r.player), key), effective + 2. * gain, "{key}");
            if key == "maxHp" { assert_eq!(r.player.max_hp, max_hp + 2. * gain); }
            assert!(!r.inventory.iter().any(|i| i.id == id));
        }
    }
    #[test]
    fn loot_redesign_power_fractions_survive_worn_enhancement_rounding() {
        let mut r = run();
        r.whole_power_potions_birth = Field::Missing;
        r.power_rings_birth = Field::Missing;
        let ring = r.next_id;
        r.next_id += 1.;
        r.inventory.push(Item {
            id: ring, kind: "ring".into(),
            enhancements: vec![crate::ItemEnhancementsEntry {
                bonus: crate::PartialStats { accuracy: 1.25.into(), dr: 1.25.into(), max_hp: 1.25.into(),
                    ..Default::default() },
                ..Default::default()
            }],
            ..Default::default()
        });
        let before = crate::combat::effective_stats(&r, &r.player);
        // Isolate the equipment derivation; the dispatch/validation path is covered above.
        for (stat, gain) in [("accuracy", 4.5_f64), ("dr", 2.25), ("maxHp", 31.5)] {
            crate::combat::add_stat(&mut r.player.stats, stat, gain);
            r.player.conditions.insert(granted_fraction_key(stat).unwrap().into(), gain.fract());
        }
        let after = crate::combat::effective_stats(&r, &r.player);
        assert_eq!(after.accuracy, before.accuracy + 4.5);
        assert_eq!(after.dr, before.dr + 2.25);
        assert_eq!(after.max_hp.value_or(0.), before.max_hp.value_or(0.) + 31.5);
    }
    #[test]
    fn loot_redesign_hearts_only_grant_blessings_and_energy() {
        let mut r = run();
        r.player.energy = 10.;
        let stats = r.player.stats.clone();
        let a = crate::population::create_actor_revision("hemogoblin",5000.,3.,4.,false,52.).unwrap();
        let mut item = crate::inventory::heart_for_revision(&a,r.next_id,52.).unwrap();
        let (id, exp, energy) = (item.id,item.exp.value_or(0.),item.energy.value_or(0.));
        heart_payload(&r,&mut item);
        assert!(item.bonus.is_missing());
        r.next_id += 1.;
        r.inventory.push(item);
        let prior = r.run_stats.as_ref().map_or(0.,|s|s.blessings_received);
        crate::inventory::command(&mut r,&Command::Use{id}).unwrap();
        assert_eq!(r.player.stats,stats);
        assert_eq!(r.player.energy,10.+energy);
        assert_eq!(r.run_stats.as_ref().unwrap().blessings_received,prior+exp);
    }
    #[test]
    fn loot_redesign_magick_upgrades_only_the_chosen_amulet_and_survives_storage() {
        use crate::revision50_amulet_effects::{make_amulet, Effect};
        let mut r = run();
        let id = potion(&mut r, MAGICK);
        let target = r.next_id; r.next_id += 2.;
        r.inventory.push(make_amulet(Effect::Lightning,target).unwrap());
        r.inventory.push(make_amulet(Effect::Firebolt,target+1.).unwrap());
        let tick = r.tick;
        assert!(!crate::engine::dispatch(&mut r,&Command::DrinkMagick{id,amulet:id}).unwrap().took_turn);
        assert_eq!(r.tick,tick);
        assert!(crate::engine::dispatch(&mut r,&Command::DrinkMagick{id,amulet:target}).unwrap().used_item);
        let restored = crate::storage::deserialize(&crate::storage::serialize(&r).unwrap()).unwrap();
        assert!(current(&restored));
        assert_eq!(restored.inventory.iter().find(|i|i.id==target).unwrap().amulet_tier.value_or(1.),2.);
        assert_eq!(restored.inventory.iter().find(|i|i.id==target+1.).unwrap().amulet_tier.value_or(1.),1.);
        assert_eq!(crate::inventory::quantity(restored.inventory.iter().find(|i|i.id==id).unwrap()),1.);
        assert_eq!(crate::temporal::Snapshot::capture(&r).value().unwrap()["lootRedesignBirth"],true);
    }
    #[test]
    fn loot_redesign_magick_refills_the_new_reserve_cap_and_preserves_legacy_replays() {
        use crate::revision50_amulet_effects::{make_amulet, Effect};
        let fresh=run();
        for (effect, old_tier, initial, expected) in [
            ("lightning", 1., Some(0.), 10.),
            ("lightning", 1., None, 10.),
            ("teleportation", 2., Some(3.), 40.),
            ("beckoning", 2., Some(3.), 30.),
        ] {
            let mut r=fresh.clone();
            r.unlimited_control_amulets_from=0usize.into();
            let potion_id=potion(&mut r, MAGICK);
            let target=r.next_id;
            r.next_id+=2.;
            let mut chosen=Item{id:target,kind:"amulet".into(),effect:effect.to_owned().into(),
                glyph:"\"".into(),identified:true.into(),amulet_tier:old_tier.into(),..Default::default()};
            if let Some(energy)=initial {
                crate::revision50_amulets::initialize_item_for_revision(&mut chosen,52.).unwrap();
                let reserve=chosen.amulet_state.as_mut().unwrap();
                reserve.energy=energy;
                reserve.ready_at_half_tick=4;
            }
            let mut other=make_amulet(Effect::Firebolt,target+1.).unwrap();
            other.amulet_state.as_mut().unwrap().energy=2.;
            r.inventory.extend([chosen,other]);
            let cmd=Command::DrinkMagick{id:potion_id,amulet:target};
            assert!(crate::engine::dispatch(&mut r,&cmd).unwrap().used_item);
            let restored=crate::storage::deserialize(&crate::storage::serialize(&r).unwrap()).unwrap();
            let selected=restored.inventory.iter().find(|i|i.id==target).unwrap();
            assert_eq!(selected.amulet_tier.value_or(1.),old_tier+1.);
            let reserve=selected.amulet_state.as_ref().unwrap();
            assert_eq!(reserve.energy,expected);
            assert_eq!(reserve.ready_at_half_tick,if initial.is_some(){4}else{0});
            let untouched=restored.inventory.iter().find(|i|i.id==target+1.).unwrap();
            assert_eq!(untouched.amulet_state.as_ref().unwrap().energy,2.);
            assert_eq!(crate::inventory::quantity(restored.inventory.iter().find(|i|i.id==potion_id).unwrap()),1.);
        }
        let mut legacy=fresh;
        legacy.unlimited_control_amulets_from=Field::Missing;
        let id=potion(&mut legacy, MAGICK);
        let target=legacy.next_id;
        legacy.next_id+=1.;
        let mut item=make_amulet(Effect::Lightning,target).unwrap();
        item.amulet_state.as_mut().unwrap().energy=3.;
        legacy.inventory.push(item);
        assert!(crate::engine::dispatch(&mut legacy,&Command::DrinkMagick{id,amulet:target}).unwrap().used_item);
        let upgraded=legacy.inventory.iter().find(|i|i.id==target).unwrap();
        assert_eq!(upgraded.amulet_tier.value_or(1.),2.);
        assert_eq!(upgraded.amulet_state.as_ref().unwrap().energy,3.);
    }

    #[test]
    fn loot_redesign_seed_record_regenerates_scheduled_loot() {
        let r = crate::startup::create_avatar_run("0-5-11:loot-redesign-seed-record").unwrap();
        for (strong, small, whole, offense, accuracy) in [
            (true.into(), true.into(), true.into(), 6., 5.),
            (true.into(), true.into(), Field::Missing, 6., 4.5),
            (true.into(), Field::Missing, Field::Missing, 24., 18.),
            (Field::Missing, Field::Missing, Field::Missing, 8., 6.),
        ] {
            let mut r = r.clone();
            r.strong_power_potions_birth = strong;
            r.small_power_potions_birth = small.clone();
            r.whole_power_potions_birth = whole.clone();
            if whole.is_missing() { r.power_rings_birth = Field::Missing; }
            let record = crate::replay::ReplayRecord::from_run(&r);
            let replay = crate::replay::ReplaySession::create(record,false).unwrap();
            assert!(current(&replay.engine.run));
            assert_eq!(replay.engine.run.small_power_potions_birth, small);
            assert_eq!(power_choices(&replay.engine.run).next().unwrap().2, offense);
            assert_eq!(replay.engine.run.whole_power_potions_birth, whole);
            assert_eq!(power_choices(&replay.engine.run).nth(1).unwrap().2, accuracy);
            let restored = crate::storage::deserialize(&crate::storage::serialize(&r).unwrap()).unwrap();
            assert_eq!(restored.small_power_potions_birth, small);
            assert_eq!(power_choices(&restored).next().unwrap().2, offense);
            assert_eq!(restored.whole_power_potions_birth, whole);
            assert_eq!(power_choices(&restored).nth(1).unwrap().2, accuracy);
            if !whole.is_missing() {
                assert_eq!(r.ground,replay.engine.run.ground);
            } else {
                assert!(replay.engine.run.ground.values().all(|items|
                    items.iter().all(|g| crate::power_rings::tier(&g.item).is_none())));
            }
        }
    }
}
