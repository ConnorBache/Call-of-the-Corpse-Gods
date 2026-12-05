//! Exact v48 corpse and burning helper semantics. Scheduler owns revival gates.
use crate::{Actor, Field, Run};

const HEART_ITEM: &str = "corpseHeartItem";
const STOMPED: &str = "corpseStomped";
const HEART_TAKEN: &str = "corpseHeartTaken";

pub(crate) fn link_dropped_heart(corpse: &mut Actor, item_id: f64) {
    corpse.conditions.insert(HEART_ITEM.into(), item_id);
}

pub(crate) fn mark_stomped(corpse: &mut Actor) {
    if corpse.conditions.contains_key(HEART_ITEM) {
        corpse.conditions.insert(STOMPED.into(), 1.);
    }
}

/// Pickup-only scan across floors: the heart and corpse can fall or drift apart.
/// The unique item ID avoids matching a different creature of the same species.
pub(crate) fn record_heart_pickups(r: &mut Run, ids: &std::collections::HashSet<u64>) {
    if ids.is_empty() { return; }
    let linked: Vec<_> = r.actors.values().flat_map(|actors| actors.iter())
        .filter(|a| !a.conditions.contains_key(HEART_TAKEN)
            && a.conditions.get(HEART_ITEM).is_some_and(|id| ids.contains(&id.to_bits())))
        .map(|a| a.id).collect();
    for id in linked {
        if let Some(a) = crate::engine::actor_any_mut(r, id) {
            a.conditions.insert(HEART_TAKEN.into(), 1.);
        }
    }
}

pub fn heart_harvested(a: &Actor) -> bool {
    a.conditions.contains_key(STOMPED) && a.conditions.contains_key(HEART_TAKEN)
}
pub fn has_permanent_burning(a: &Actor) -> bool {
    a.abilities.iter().any(|x| x == "enemy:beast:everburn")
        && a.abilities.iter().any(|x| x == "enemy:beast:fire-immunity")
}
pub fn is_bastidion(a: &Actor) -> bool {
    let name = a
        .name
        .strip_prefix("Mercuria’s ")
        .or_else(|| a.name.strip_prefix("Mercuria's "))
        .unwrap_or(&a.name);
    matches!(name, "Bastidion" | "Vent Fungus" | "Corpse Fungus")
}
pub fn can_revive_corpse(a: &Actor) -> bool {
    !is_bastidion(a) && !a.abilities.iter().any(|x| x == "enemy:beast:no-revival")
}
pub fn corpse_revival_chance(age: f64) -> f64 {
    if age <= 80. {
        0.
    } else {
        ((1. + ((age - 81.) / 3.).floor()) / 100.).min(1.)
    }
}
pub fn reset_corpse_revival(a: &mut Actor) {
    a.corpse_age = Field::Value(0.);
    a.conditions.shift_remove("monsterPhoenixRolls");
}
pub fn first_roll_age(modern: bool) -> f64 {
    if modern { 161. } else { 81. }
}

fn phoenix(a: &Actor) -> bool {
    a.abilities.iter().any(|x| x == "enemy:beast:phoenix")
}

/// Remaining eligible checks. Terrain that blocks revival can postpone them.
pub fn revival_window(a: &Actor, modern: bool) -> Option<(usize, usize)> {
    if !a.dead.value_or(false) || !can_revive_corpse(a) { return None; }
    let age=a.corpse_age.value_or(0.);
    let earliest=(first_roll_age(modern)-age).max(1.) as usize;
    let latest=if phoenix(a) {
        let rolls=a.conditions.get("monsterPhoenixRolls").copied().unwrap_or(0.) as usize;
        earliest + (if modern {8usize} else {7usize}).saturating_sub(rolls)
    } else {
        let certainty=if modern {758.} else {378.};
        (certainty-age).max(1.) as usize
    };
    Some((earliest,latest))
}

pub fn corpse_roll_chance(a: &Actor) -> f64 { corpse_roll_chance_with(a,false) }
pub(crate) fn corpse_roll_chance_with(a: &Actor, modern: bool) -> f64 {
    let age = a.corpse_age.value_or(0.);
    if age < first_roll_age(modern) { return 0.; }
    if phoenix(a) {
        let rolls=a.conditions.get("monsterPhoenixRolls").copied().unwrap_or(0.);
        let (initial,cap)=if modern { (0.005,8.) } else { (0.01,7.) };
        (initial*2f64.powf(rolls.min(cap))).min(1.)
    } else if modern {
        ((1.+((age-161.)/3.).floor())/200.).min(1.)
    } else {
        corpse_revival_chance(age)
    }
}
pub fn roll_corpse_revival(a: &mut Actor, random: impl FnOnce() -> f64) -> bool {
    roll_corpse_revival_with(a,false,random)
}

/// Exactly one sample even at certainty; no sample for ineligible corpses.
pub(crate) fn roll_corpse_revival_with(a: &mut Actor, modern: bool, random: impl FnOnce() -> f64) -> bool {
    if !a.dead.value_or(false) || !can_revive_corpse(a) { return false; }
    let chance=corpse_roll_chance_with(a,modern);
    if chance <= 0. { return false; }
    let success=random()<chance;
    if phoenix(a) {
        let rolls=a.conditions.get("monsterPhoenixRolls").copied().unwrap_or(0.);
        a.conditions.insert("monsterPhoenixRolls".into(),(rolls+1.).min(if modern {8.} else {7.}));
    }
    success
}
pub fn advance_corpse_burning(a: &mut Actor, elapsed: f64) {
    if !a.dead.value_or(false) {
        return;
    }
    if let Some(b) = a.conditions.get_mut("burning") {
        if *b > 0. {
            *b = (*b - elapsed).max(0.)
        }
    }
    if a.conditions.get("burning").copied().unwrap_or(0.) <= 0. {
        a.conditions.shift_remove("burningOwner");
        a.conditions.shift_remove("burningPlayer");
    }
}
/// Revisioned ignition keeps the public frozen helper and legacy samples intact.
/// Scale a fresh burn before merging it with an existing duration.
pub fn apply_burning_run(r: &mut crate::Run, id: f64, revision: f64, random: f64,
    owner: Option<f64>, player: Option<f64>, strength: Option<f64>) -> f64 {
    let Some(a) = crate::engine::actor(r,id) else {return 0.;};
    let raw = ((6. + (random * 5.).floor()) * strength.unwrap_or(1.)).ceil();
    let duration = crate::monster_statuses::status_duration(r,a,raw);
    let a = crate::engine::actor_mut_trusted(r,id).unwrap();
    if crate::revision51_ichor_fire::extinguish(revision,a) || crate::revision50_potions::fire_immune(a) {return 0.;}
    apply_burning_duration(a,duration,owner,player)
}
pub fn apply_burning_revision(
    a: &mut Actor,
    revision: f64,
    random: f64,
    owner: Option<f64>,
    player: Option<f64>,
    strength: Option<f64>,
) -> f64 {
    if crate::revision51_ichor_fire::extinguish(revision, a) { return 0.; }
    apply_burning(a, random, owner, player, strength)
}
pub fn apply_burning(
    a: &mut Actor,
    random: f64,
    owner: Option<f64>,
    player: Option<f64>,
    strength: Option<f64>,
) -> f64 {
    if crate::revision50_potions::fire_immune(a) {return 0.;}
    let duration = ((6. + (random * 5.).floor()) * strength.unwrap_or(1.)).ceil();
    apply_burning_duration(a,duration,owner,player)
}
fn apply_burning_duration(a: &mut Actor, duration:f64, owner:Option<f64>, player:Option<f64>) -> f64 {
    let old = a.conditions.get("burning").copied().unwrap_or(0.);
    a.conditions.insert("burning".into(), old.max(duration));
    if let Some(v) = owner {
        a.conditions.insert("burningOwner".into(), v);
    }
    if let Some(v) = player {
        let prior = a.conditions.get("burningPlayer").copied().unwrap_or(0.);
        a.conditions.insert("burningPlayer".into(), prior.max(v));
    }
    duration
}
pub fn revive_corpse(a: &mut Actor, tick: f64) {
    if !can_revive_corpse(a) {
        return;
    }
    let copy = a.id == 0.
        || a.conditions.get("miniMe") == Some(&1.)
        || a.conditions.get("halfHereClone") == Some(&1.);
    const KEEP: &[&str] = &[
        "paleTraitsInitialized",
        "bestiaryTraitsInitialized",
        "godbeastDepth",
        "ichorFishDepth",
        "fungalGasType",
        "enemyKind",
        "stealth",
        "weaponDamage",
        "offenseMultiplier",
        "tier",
        "maxAbilityCost",
        "monsterUrsaPartnerId",
        "monsterLinkedMechId",
        "monsterLinkedInventorId",
        "monsterWendigoLevel",
        "skinWalkerDisguise",
        "witchSummoned",
        "cornDimensionResident",
    ];
    // New R52-only birth coefficients are body properties, not curable statuses.
    // These keys cannot be admitted in older revisions, preserving legacy revival.
    a.conditions.retain(|k, _| KEEP.contains(&k.as_str()) || crate::balance52::condition_key(k));
    a.dead = Field::Value(false);
    a.state = "wandering".into();
    a.perfect = Field::Value(false);
    a.order = Field::Missing;
    a.last_seen = Field::Missing;
    let round = |v: f64| (v + 0.5).floor();
    if !copy {
        a.max_hp = a.conditions.get(crate::rooms_population::BIRTH_HP).copied().unwrap_or_else(|| 100.
            + 6. * round(
                crate::combat::integer_stat(a.stats.defense)
                    + crate::combat::integer_stat(
                        crate::combat::integer_stat(a.stats.max_hp.value_or(0.)) / 6.,
                    ),
            ));
        a.base_max_hp = Field::Missing;
    }
    a.hp = if a.abilities.iter().any(|x| x == "enemy:beast:phoenix") {
        a.max_hp
    } else {
        (a.max_hp / 2.).ceil()
    };
    if a.creature_kind.as_ref().is_some_and(|s| s == "banshee")
        || a.abilities.iter().any(|x| x == "enemy:beast:banshee")
    {
        a.conditions.insert("monsterBansheeRevivedAt".into(), tick);
    }
    if has_permanent_burning(a) {
        a.conditions.insert("burning".into(), 1.);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hazard_boundaries() {
        assert_eq!(corpse_revival_chance(80.), 0.);
        assert_eq!(corpse_revival_chance(81.), 0.01);
        assert_eq!(corpse_revival_chance(83.), 0.01);
        assert_eq!(corpse_revival_chance(84.), 0.02);
        assert_eq!(corpse_revival_chance(1000.), 1.);
    }
}

#[cfg(test)]
mod current_window_tests {
    use super::*;
    #[test]
    fn slower_revives_calculate_exact_eligible_roll_window() {
        let mut a=Actor {dead:true.into(), name:"Rat".into(), ..Default::default()};
        assert_eq!(revival_window(&a,true),Some((161,758)));
        a.corpse_age=160.0.into();
        assert_eq!(corpse_roll_chance_with(&a,true),0.);
        assert_eq!(revival_window(&a,true),Some((1,598)));
        a.corpse_age=161.0.into();
        assert_eq!(corpse_roll_chance_with(&a,true),0.005);
        a.corpse_age=164.0.into();
        assert_eq!(corpse_roll_chance_with(&a,true),0.01);
        a.corpse_age=758.0.into();
        assert_eq!(corpse_roll_chance_with(&a,true),1.);
        a.corpse_age=0.0.into();
        a.abilities.push("enemy:beast:phoenix".into());
        assert_eq!(revival_window(&a,true),Some((161,169)));
        a.corpse_age=161.0.into();
        for _ in 0..8 {
            assert!(!roll_corpse_revival_with(&mut a,true,||0.99));
        }
        assert_eq!(corpse_roll_chance_with(&a,true),1.);
        a.abilities.push("enemy:beast:no-revival".into());
        assert_eq!(revival_window(&a,true),None);
    }
}
