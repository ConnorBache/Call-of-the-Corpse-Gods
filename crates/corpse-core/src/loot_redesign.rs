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
/// Use the same amounts for preview and dispatch. Existing runs retain their birth balance.
pub fn power_choices(r: &Run) -> impl Iterator<Item = (&'static str, &'static str, f64)> {
    let multiplier = if r.strong_power_potions_birth == Field::Value(true) { 3. } else { 1. };
    BASE_POWER_CHOICES.iter().map(move |&(key, label, base)| (key, label, base * multiplier))
}
pub(crate) fn validate(r: &Run) -> Result<(), String> {
    if !r.loot_redesign_birth.is_missing() && (!current(r) || !crate::fast_mode::compressed(r)) {
        return Err("Invalid loot redesign birth policy".into());
    }
    if !r.strong_power_potions_birth.is_missing()
        && !(current(r) && r.strong_power_potions_birth == Field::Value(true)) {
        return Err("Invalid strong Power potion birth policy".into());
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
            crate::inventory::take_one(r, index);
            if key == "maxHp" { crate::equipment::sync_health(r, false); }
            crate::half_here::sync(r);
            log(r, format!("You drink a Potion of Power. +{gain:.0} {label}."), "player");
            Ok(Some(true))
        }
        Command::DrinkMagick { id, amulet } => {
            let index = potion_index(r, *id, MAGICK).expect("admitted Magick potion");
            let Some(_) = crate::revision52_amulet_tiers::upgrade(r, *amulet).map_err(EngineError)?
                else { return Ok(Some(false)); };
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
    fn loot_redesign_power_triples_every_stat_in_new_runs() {
        let r = run();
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
            assert!(r.log.iter().any(|s|s == &format!("You drink a Potion of Power. +{gain:.0} {label}.")));
        }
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
    fn loot_redesign_seed_record_regenerates_scheduled_loot() {
        let r = crate::startup::create_avatar_run("0-5-11:loot-redesign-seed-record").unwrap();
        for birth in [true.into(), Field::Missing] {
            let mut r = r.clone();
            r.strong_power_potions_birth = birth.clone();
            let record = crate::replay::ReplayRecord::from_run(&r);
            let replay = crate::replay::ReplaySession::create(record,false).unwrap();
            assert!(current(&replay.engine.run));
            assert_eq!(replay.engine.run.strong_power_potions_birth,birth);
            let restored = crate::storage::deserialize(&crate::storage::serialize(&r).unwrap()).unwrap();
            assert_eq!(restored.strong_power_potions_birth,birth);
            assert_eq!(r.ground,replay.engine.run.ground);
        }
    }
}
