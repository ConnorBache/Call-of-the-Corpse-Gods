//! Depth-tiered stat jewelry for new Apollyon runs.
use crate::{Field, Item, PartialStats, Run, loot_redesign, rng::GenerationRng};

const PREFIX: &str = "power-stat:";
const STATS: usize = 6;

pub(crate) fn enabled(run: &Run) -> bool {
    run.power_rings_birth == Field::Value(true)
        && crate::apollyon::current(run)
        && loot_redesign::whole_power_potions_enabled(run)
}

fn field<'a>(bonus: &'a mut PartialStats, key: &str) -> &'a mut Field<f64> {
    match key {
        "offense" => &mut bonus.offense,
        "accuracy" => &mut bonus.accuracy,
        "dodge" => &mut bonus.dodge,
        "maxHp" => &mut bonus.max_hp,
        "dr" => &mut bonus.dr,
        "maxEnergy" => &mut bonus.max_energy,
        _ => unreachable!("Power stat {key}"),
    }
}

fn band(floor: u32) -> u32 { (floor.saturating_sub(1) / 5) + 1 }

fn roll_tier(floor: u32, rng: &mut GenerationRng) -> u32 {
    tier_for_roll(floor, rng.integer(0, 15))
}

fn tier_for_roll(floor: u32, roll: i32) -> u32 {
    let mean = 2 * band(floor);
    // Exactly the requested mean and population SD 1, on integer tiers.
    // In band 1 use positive tiers 1..4, with masses 3/8, 3/8, 1/8, 1/8.
    // Later bands use Binomial(4, 1/2) centered at the mean.
    if mean == 2 {
        match roll { 0..=5 => 1, 6..=11 => 2, 12..=13 => 3, _ => 4 }
    } else {
        mean - 2 + match roll { 0 => 0, 1..=4 => 1, 5..=10 => 2, 11..=14 => 3, _ => 4 }
    }
}

fn make(id: f64, floor: u32, rng: &mut GenerationRng) -> Item {
    let index = rng.integer(0, STATS as i32 - 1) as usize;
    let key = loot_redesign::whole_power_choices().nth(index).expect("Six whole-number Power choices").0;
    make_at_tier(id, key, roll_tier(floor, rng)).expect("Rolled a valid Power ring")
}

pub(crate) fn make_at_tier(id: f64, key: &str, tier: u32) -> Option<Item> {
    if !(1..=19).contains(&tier) { return None; }
    let (_, label, gain) = loot_redesign::whole_power_choices().find(|(candidate, _, _)| *candidate == key)?;
    let mut bonus = PartialStats::default();
    *field(&mut bonus, key) = (gain * f64::from(tier)).into();
    let suffix = if tier == 1 { String::new() } else { format!(" +{}", tier - 1) };
    Some(Item { id, name: format!("{label} Ring{suffix}"), kind: "ring".into(), glyph: "=".into(),
        effect: format!("{PREFIX}{key}").into(), identified: true.into(), bonus: bonus.into(),
        ..Default::default() })
}

pub fn tier(item: &Item) -> Option<u32> {
    if item.kind != "ring" { return None; }
    let key = item.effect.as_ref()?.strip_prefix(PREFIX)?;
    let (_, _, gain) = loot_redesign::whole_power_choices().find(|&(k, _, _)| k == key)?;
    let b = item.bonus.as_ref()?;
    let bonus = match key {
        "offense" => &b.offense, "accuracy" => &b.accuracy, "dodge" => &b.dodge,
        "maxHp" => &b.max_hp, "dr" => &b.dr, "maxEnergy" => &b.max_energy, _ => return None,
    };
    let exact = bonus.as_ref()? / gain;
    (exact.fract() == 0. && (1. ..=19.).contains(&exact)).then_some(exact as u32)
}

pub(crate) fn guaranteed_floor(seed: &str, floor: u32) -> u32 {
    let band = band(floor);
    let mut rng = crate::population::population_random(&format!("{seed}:band:{band}:guaranteed-power-ring"));
    (band - 1) * 5 + rng.integer(1, 2) as u32
}

pub(crate) fn promote_pool_ring(item: &mut Item, floor: u32, rng: &mut GenerationRng, other_types: usize) {
    // The base pool already drew uniformly from its usual named rings. Replace
    // this slot with probability 6/(base+6), yielding one uniform combined pool.
    if item.kind == "ring" && rng.integer(0, (other_types + STATS - 1) as i32) < STATS as i32 {
        *item = make(item.id, floor, rng);
    }
}

pub(crate) fn floor_loot(run: &mut Run, depth: u32, items: &mut Vec<Item>, other_types: usize) {
    if !enabled(run) { return; }
    let floor = crate::fast_mode::display_depth(run, depth as f64) as u32;
    let mut rng = crate::population::population_random(&format!("{}:floor:{floor}:power-rings", run.seed));
    for item in items.iter_mut() { promote_pool_ring(item, floor, &mut rng, other_types); }
    if guaranteed_floor(&run.seed, floor) == floor {
        items.push(make(run.next_id, floor, &mut rng));
        run.next_id += 1.;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_ring_discrete_tier_moments_are_exact() {
        for floor in 1..=40 {
            let tiers: Vec<_> = (0..16).map(|roll| tier_for_roll(floor, roll)).collect();
            let mean = 2 * band(floor);
            assert!(tiers.iter().all(|&t| (1..=18).contains(&t)));
            assert_eq!(tiers.iter().sum::<u32>(), 16 * mean);
            assert_eq!(tiers.iter().map(|t| t.abs_diff(mean).pow(2)).sum::<u32>(), 16);
        }
    }

    #[test]
    fn power_ring_bonuses_equal_potions_and_are_removed_when_dropped() {
        let mut r = crate::startup::create_avatar_run("0-5-11:power-ring-pickup").unwrap();
        r.inventory.clear();
        r.ground_at_mut(r.depth).clear();
        r.actors_at_mut(r.depth).clear();
        let mut got = std::collections::HashSet::new();
        for seed in 1..=64 {
            let item = make(r.next_id, 11, &mut GenerationRng::new(seed));
            let key = item.effect.as_ref().unwrap().strip_prefix(PREFIX).unwrap();
            if !got.insert(key.to_owned()) { continue; }
            r.next_id += 1.;
            let n = tier(&item).unwrap();
            let (_, _, gain) = loot_redesign::power_choices(&r).find(|&(k, _, _)| k == key).unwrap();
            let before = crate::combat::effective_stats(&r, &r.player);
            let hp = r.player.max_hp;
            let mut expected = before.clone();
            crate::combat::add_stat(&mut expected, key, f64::from(n) * gain);
            let id = item.id;
            let (x,y) = (r.player.x,r.player.y);
            r.ground_at_mut(r.depth).push(crate::GroundItem {x,y,item:item.clone(),..Default::default()});
            assert_eq!(crate::inventory::collect_underfoot(&mut r, 20.).unwrap(), 1);
            assert_eq!(crate::combat::effective_stats(&r, &r.player), expected, "{key}");
            if key == "maxHp" { assert_eq!(r.player.max_hp, hp + f64::from(n) * gain); }
            assert_eq!(crate::inventory::command(&mut r, &crate::Command::Drop{id}).unwrap(),Some(true));
            assert_eq!(crate::combat::effective_stats(&r, &r.player), before);
            assert_eq!(r.player.max_hp, hp);
            r.ground_at_mut(r.depth).clear();
        }
        assert_eq!(got.len(), STATS);
        assert!(!got.contains("perception"));
    }

    #[test]
    fn power_ring_floor_schedule_and_pool_are_seeded_and_birth_versioned() {
        let r = crate::startup::create_avatar_run("0-5-11:power-rings-schedule").unwrap();
        let mut saw = [false; 2];
        for i in 0..128 {
            let seed = format!("power-ring-guarantee-{i}");
            let mut r = r.clone();
            r.seed = seed;
            for floor in 1..=40 {
                let guaranteed = guaranteed_floor(&r.seed, floor);
                let b = (floor - 1) / 5 * 5;
                assert!((b + 1..=b + 2).contains(&guaranteed));
                saw[(guaranteed - b - 1) as usize] = true;
                let mut items = Vec::new();
                floor_loot(&mut r, floor, &mut items, 10);
                assert_eq!(items.len(), usize::from(floor == guaranteed));
                if let Some(item) = items.first() { assert!(tier(item).is_some()); }
            }
        }
        assert_eq!(saw, [true; 2]);
        let mut rng = GenerationRng::new(10);
        let mut plain = 0;
        let mut made = std::collections::HashSet::new();
        for _ in 0..1024 {
            let mut item = Item {kind:"ring".into(),effect:"flight".to_owned().into(),..Default::default()};
            promote_pool_ring(&mut item, 17, &mut rng, 10);
            if tier(&item).is_some() { made.insert(item.effect.as_ref().unwrap().clone()); }
            else { plain += 1; }
        }
        assert!(plain > 550 && plain < 740);
        assert_eq!(made.len(), STATS);

        let record = crate::replay::ReplayRecord::from_run(&r);
        let live = crate::replay::ReplaySession::create(record.clone(),false).unwrap().engine.run;
        assert!(enabled(&live));
        assert_eq!(live.ground, r.ground);
        let saved = crate::storage::deserialize(&crate::storage::serialize(&r).unwrap()).unwrap();
        assert!(enabled(&saved));
        assert_eq!(saved.ground, r.ground);
        let mut old = record;
        old.power_rings_birth = Field::Missing;
        let old = crate::replay::ReplaySession::create(old,false).unwrap().engine.run;
        assert!(!enabled(&old));
        assert!(old.ground.values().all(|items| items.iter().all(|g| tier(&g.item).is_none())));
    }
}
