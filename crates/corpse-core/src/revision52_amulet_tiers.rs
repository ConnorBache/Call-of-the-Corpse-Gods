//! R52 amulet tiers. Mechanics and presentation share these profiles.
//! No RNG, energy initialization, actor scaling, or loaded-item depth inference.
use crate::{Actor, Field, Item, Run};

pub const ROOTS_DAMAGE: &str = "r52RootsDamage";
/// Strongest naturally generated amulet.
pub const MAX_TIER: u8 = 9;
/// Magick's upper bound.
pub const UPGRADE_MAX_TIER: u8 = 100;
// Historical fitted packets; tier one also supplies the live base damage.
// Columns: Lightning, Firebolt, Acid, Iceblast, Floods, Poison/tick, Roots/tick.
pub const DAMAGE: [[f64; 7]; 9] = [
    [50.,80.,40.,30.,20.,6.,3.],
    [54.,81.,51.,45.,35.,14.,11.],
    [56.,82.,54.,46.,42.,15.,12.],
    [57.,83.,55.,49.,43.,17.,17.],
    [71.,84.,67.,67.,61.,24.,22.],
    [72.,85.,68.,68.,62.,25.,23.],
    [73.,86.,69.,69.,63.,26.,24.],
    [87.,92.,87.,82.,77.,27.,25.],
    [93.,93.,93.,88.,84.,28.,26.],
];
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Profile {
    pub tier: u8,
    pub direct_damage: f64,
    pub periodic_damage: f64,
    pub range: Option<f64>,
    pub duration: Option<f64>,
}
pub fn enabled(r: &Run) -> bool { r.simulation_revision.value_or(29.) == 52. }
/// Retired powers remain readable in old saves, never usable in current runs.
pub fn retired(r: &Run, item: &Item) -> bool {
    crate::amulet_rules::current(r) && item.kind == "amulet" && matches!(item.effect.as_ref().map(String::as_str), Some("acid" | "floods"))
}
pub const RETIRED_MESSAGE: &str = "This amulet has been retired.";
pub fn tier_for_depth(depth: u32) -> u8 { (depth.clamp(1,40) / 5 + 1) as u8 }
pub fn valid_item(item: &Item, revision: f64) -> bool {
    valid_item_with_limit(item, revision, UPGRADE_MAX_TIER)
}
pub(crate) fn valid_item_with_limit(item: &Item, revision:f64, limit:u8) -> bool {
    match item.amulet_tier {
        Field::Missing => true,
        Field::Null => false,
        Field::Value(n) => revision == 52. && crate::revision50_amulet_effects::is_amulet(item)
            && n.is_finite() && n.fract() == 0. && (1. ..=f64::from(limit)).contains(&n),
    }
}
/// Birth-only O(effect/name bytes). Repeated calls cannot upgrade/refill an item.
/// Unknown-depth legacy constructors deliberately leave tier missing (base one).
pub fn initialize_birth(item: &mut Item, revision: f64, depth: u32) -> Result<(), String> {
    if !valid_item(item, revision) { return Err("Invalid amulet tier".into()); }
    if revision != 52. || !crate::revision50_amulet_effects::is_amulet(item) { return Ok(()); }
    if item.amulet_tier.is_missing() {
        if !(1..=40).contains(&depth) { return Err("Invalid amulet birth floor".into()); }
        assign_birth(item, tier_for_depth(depth));
    }
    Ok(())
}
/// Authored special reward. Never retier existing inventory or floor items.
pub(crate) fn initialize_max_birth(item: &mut Item, revision: f64) -> Result<(), String> {
    if revision != 52. || !valid_item(item, revision) || !crate::revision50_amulet_effects::is_amulet(item) {
        return Err("Maximum tier reward requires an R52 amulet".into());
    }
    if item.amulet_tier.is_missing() { assign_birth(item, MAX_TIER); }
    Ok(())
}
/// Scripted Witch coven reward: one tier over the depth reference.
pub(crate) fn coven_tier(depth: u32) -> u8 {
    tier_for_depth(depth).saturating_add(1).min(MAX_TIER)
}

pub(crate) fn initialize_coven_birth(item: &mut Item, revision: f64, depth: u32) -> Result<(), String> {
    if revision != 52. || !item.amulet_tier.is_missing()
        || !crate::revision50_amulet_effects::is_amulet(item) {
        return Err("Invalid coven reward amulet".into());
    }
    assign_birth(item, coven_tier(depth));
    Ok(())
}

fn assign_birth(item: &mut Item, tier: u8) {
    item.amulet_tier = (tier as f64).into();
    item.name = format!("Tier {tier} {}", crate::revision50_amulet_effects::display_name(item).unwrap());
}
/// Preserve authored tiers 1–9. Further tiers advance by the ceiling of
/// the mean authored gain per tier in this column (at least one).
fn extrapolated_step(c:usize) -> f64 {
    ((DAMAGE[8][c] - DAMAGE[0][c]) / 8.).ceil().max(1.)
}
fn damage_at_tier(tier:u8) -> [f64;7] {
    if tier <= MAX_TIER { return DAMAGE[usize::from(tier-1)]; }
    std::array::from_fn(|c| DAMAGE[8][c] + extrapolated_step(c)*f64::from(tier-MAX_TIER))
}
// Indexed exactly like DAMAGE; retired effects keep their historical curve.
const LINEAR_POISON_STEP: f64 = 1.;
const LINEAR_STEPS: [(usize, f64); 4] = [(0, 4.), (1, 6.), (3, 3.), (5, LINEAR_POISON_STEP)];

/// Keep the released tier curve on older seed worlds and checkpoints.
pub fn alternating(r:&Run) -> bool {
    crate::amulet_rules::unlimited_control(r)
}
pub(crate) fn upgraded_steps(rank:u8)->f64 {f64::from(rank + rank/2)}
pub fn reserve_capacity(item:&Item,revision:f64,modern:bool)->f64 {
    let base=crate::revision52_reserves::capacity(revision);
    let n=(item.amulet_tier.value_or(1.) as u8).clamp(1,UPGRADE_MAX_TIER)-1;
    if revision!=52. || !modern || item.kind!="amulet" {return base;}
    base+match item.effect.as_ref().map(String::as_str) {
        Some("beckoning")=>10.*f64::from(n),
        Some("teleportation")=>10.*upgraded_steps(n),
        _=>0.,
    }
}
pub(crate) fn wall_dimensions(r:&Run,tier:u8)->(i32,i32) {
    let n=if alternating(r) {i32::from(tier.saturating_sub(1))}else{0};
    (3+n/2,1+n/4)
}
fn damage_for_run(r: &Run, tier: u8) -> [f64; 7] {
    let mut damage = damage_at_tier(tier);
    if alternating(r) || r.linear_amulet_damage_birth.value_or(false) {
        for (column, step) in LINEAR_STEPS {
            damage[column] = DAMAGE[0][column] + step * if alternating(r) {upgraded_steps(tier-1)} else {f64::from(tier-1)};
        }
    }
    damage
}

pub(crate) fn limit(r:&Run) -> u8 {
    if crate::loot_redesign::current(r) { UPGRADE_MAX_TIER } else { MAX_TIER }
}
pub fn can_upgrade(r:&Run,item:&Item) -> bool {
    crate::loot_redesign::current(r) && !retired(r,item)
        && profile(r,item).is_some_and(|p| p.tier < UPGRADE_MAX_TIER)
}
/// Changes only tier and canonical name. Payment and action are caller-owned.
pub fn upgrade(r:&mut Run,amulet_id:f64) -> Result<Option<u8>,String> {
    let Some(at)=r.inventory.iter().position(|i| i.id==amulet_id) else { return Ok(None); };
    if !can_upgrade(r,&r.inventory[at]) { return Ok(None); }
    let modern=alternating(r);
    let item=&mut r.inventory[at];
    // A larger bar retains the charge it already held.
    if modern && item.amulet_state.is_missing()
        && matches!(item.effect.as_ref().map(String::as_str),Some("beckoning"|"teleportation")) {
        crate::revision50_amulets::initialize_item_with_policy(item,52.,true)
            .map_err(|e|format!("Cannot preserve upgrade reserve charge: {e:?}"))?;
    }
    let tier=item.amulet_tier.value_or(1.) as u8 + 1;
    assign_birth(item,tier);
    Ok(Some(tier))
}
/// O(effect bytes), no allocation. Missing tier is always authored base one.
pub fn profile(r: &Run, item: &Item) -> Option<Profile> {
    if !valid_item_with_limit(item,r.simulation_revision.value_or(29.),limit(r)) || !crate::revision50_amulet_effects::is_amulet(item) { return None; }
    let tier = if enabled(r) { item.amulet_tier.value_or(1.) as u8 } else { 1 };
    let d = damage_for_run(r, tier); let extra = (tier-1) as f64;
    let mut p = Profile { tier, direct_damage:0., periodic_damage:0., range:None, duration:None };
    match item.effect.as_ref()?.as_str() {
        "lightning" => p.direct_damage=d[0],
        "firebolt" => p.direct_damage=d[1],
        "acid" => { p.direct_damage=d[2];p.range=Some(8.);p.duration=Some(6.); },
        "iceblast" => { p.direct_damage=d[3];p.duration=Some(3.); },
        "floods" => { p.direct_damage=d[4];p.duration=Some(12.); },
        "poison" => { p.periodic_damage=d[5];p.duration=Some(20.); },
        "roots" => { p.periodic_damage=d[6];p.range=Some(6.);p.duration=Some(4.); },
        "blinking" => p.range=Some(10.+extra),
        "beckoning" | "teleportation" => p.range=Some(8.+extra),
        "discord" => { p.range=Some(8.);p.duration=Some(6.+extra); },
        "obstruction" => p.duration=Some(8.+extra),
        _ => return None,
    }
    if crate::amulet_rules::current(r) {
        match item.effect.as_ref()?.as_str() {
            "beckoning" => {
                p.range=None;
                if crate::loot_redesign::current(r) { p.duration=Some(1.+extra); }
            },
            "discord" => p.range=None,
            "roots" => {p.periodic_damage=0.;p.duration=Some(8.+if crate::loot_redesign::current(r) {extra} else {0.});},
            _ => {},
        }
    }
    if alternating(r) {match item.effect.as_ref()?.as_str() {
        "blinking"=>p.range=Some(10.+upgraded_steps(tier-1)),
        "discord"=>p.duration=Some(6.+upgraded_steps(tier-1)),
        "beckoning"=>p.duration=Some(1.+f64::from((tier-1)/2)),
        _=>{},
    }}
    if crate::amulet_rules::unlimited_control(r) && matches!(item.effect.as_ref()?.as_str(),"roots"|"teleportation") {p.range=None;}
    Some(p)
}
pub fn display_name(r:&Run,item:&Item)->Option<String> {
    let name=crate::revision50_amulet_effects::display_name(item)?;
    if retired(r,item) {Some(format!("Retired Tier {} {name}",profile(r,item)?.tier))}
    else if enabled(r) {Some(format!("Tier {} {name}",profile(r,item)?.tier))} else {Some(name.into())}
}
pub fn description(r:&Run,item:&Item)->Option<String> {
    if retired(r,item) {return Some(RETIRED_MESSAGE.into());}
    if !enabled(r) {return crate::revision50_amulet_effects::description(item).map(str::to_owned);}
    let p=profile(r,item)?;
    Some(match item.effect.as_ref()?.as_str() {
        "lightning"=>format!("Fires a piercing bolt for {} lightning damage.",p.direct_damage),
        "firebolt"=>format!("Fires a bolt for {} fire damage, igniting creatures and flammable terrain.",p.direct_damage),
        "poison"=>format!("Fires a projectile that poisons its target for {} damage per normal turn for 20 turns.",p.periodic_damage),
        "iceblast"=>format!("Deals {} cold damage and slows creatures for 3 turns in a 3×3 area, leaving ice.",p.direct_damage),
        "acid"=>format!("Fires a projectile that deals {} damage and reduces the target’s DR by 10 for 6 turns.",p.direct_damage),
        "blinking"=>format!("Blink along a {} tile line.",p.range?),
        "discord"=>format!("Makes a creature and all other creatures hostile to each other for {} turns.",p.duration?),
        "obstruction" if alternating(r)=>{let (length,width)=wall_dimensions(r,p.tier);format!("Creates a {length}×{width} wall perpendicular to your aim for {} turns.",p.duration?)},
        "obstruction"=>format!("Creates a three-tile wall perpendicular to your aim for {} turns.",p.duration?),
        "beckoning" if crate::loot_redesign::current(r) => {
            let n=p.duration?;
            let actions=if n==1. {"action".into()} else {format!("{n} actions")};
            format!("Pulls a creature next to you. An enemy skips its next {actions}.")
        },
        "roots"=>if crate::amulet_rules::current(r) {format!("Roots a creature in place for {} turns.",p.duration?)} else {format!("Roots a creature in place for 4 turns, dealing {} damage each normal turn.",p.periodic_damage)},
        "floods"=>format!("Sends a 3×5 wave that deals {} damage, pushes creatures up to 2 tiles, extinguishes fire, and leaves shallow water for 12 turns. Existing shallow water consumes each lane and becomes deep water for 12 turns.",p.direct_damage),
        _=>crate::revision50_amulet_effects::description(item)?.into(),
    })
}
pub fn details(r:&Run,item:&Item)->Option<String> {
    if retired(r,item) {return None;}
    if !enabled(r) {return crate::revision50_amulet_effects::details_for_run(r,item).map(str::to_owned);}
    let p=profile(r,item)?;
    Some(match item.effect.as_ref()?.as_str() {
        "blinking"=>return None,
        "beckoning"=>if crate::amulet_rules::current(r) {"Targets a visible creature at unlimited range with a clear path to you.".into()} else {format!("Targets a visible creature within {} tiles with a clear path to you.",p.range?)},
        "discord" if crate::amulet_rules::current(r)=>"Targets a visible creature at unlimited range.".into(),
        "teleportation"=>match p.range {Some(range)=>format!("Targets a visible creature within {range} tiles."),None=>"Targets a visible creature at unlimited range.".into()},
        "roots" if crate::amulet_rules::unlimited_control(r)=>"Targets a grounded, visible creature at unlimited range. Fire, teleporting, or forced movement breaks the roots.".into(),
        _=>crate::revision50_amulet_effects::details_for_run(r,item)?.into(),
    })
}
pub fn valid_condition(key:&str,value:f64,revision:f64)->bool {
    valid_condition_with_limit(key,value,revision,UPGRADE_MAX_TIER,false,false)
}
pub(crate) fn valid_condition_for_run(r: &Run, key: &str, value: f64) -> bool {
    valid_condition_with_limit(key, value, r.simulation_revision.value_or(29.), limit(r),
        r.linear_amulet_damage_birth.value_or(false), alternating(r))
}
pub(crate) fn valid_condition_with_limit(key:&str,value:f64,revision:f64,limit:u8,linear_damage:bool,modern:bool)->bool {
    let valid_packet = |c:usize| {
        if DAMAGE.iter().any(|d|d[c]==value) { return true; }
        let extra=(value-DAMAGE[8][c])/extrapolated_step(c);
        extra.fract()==0. && (1. ..=f64::from(limit.saturating_sub(MAX_TIER))).contains(&extra)
    };
    if key==ROOTS_DAMAGE {return revision==52.&&valid_packet(6);}
    if key==crate::beckoning_skip::REMAINING {return revision==52.&&limit>MAX_TIER&&value.fract()==0.&&(2. ..=f64::from(limit)).contains(&value);}
    if revision==52. && key==crate::revision50_control_amulets::DISCORD {return value.fract()==0.&&(0. ..=6.+if modern {upgraded_steps(limit-1)} else {f64::from(limit-1)}).contains(&value);}
    if key==crate::revision50_amulet_effects::POISON_DAMAGE {
        return if revision != 52. { value == 6. } else if modern {
            let n=value-DAMAGE[0][5];
            (n.fract()==0. && n>=0. && n<=upgraded_steps(limit-1) && n%3.!=2.)
                || if linear_damage {(0. ..f64::from(limit)).contains(&n) && n.fract()==0.} else {valid_packet(5)}
        } else if linear_damage {
            let rank = (value - DAMAGE[0][5]) / LINEAR_POISON_STEP;
            rank.fract() == 0. && (0. ..f64::from(limit)).contains(&rank)
        } else { valid_packet(5) };
    }
    true
}
fn actor_valid(a:&Actor,revision:f64,limit:u8,linear_damage:bool,modern:bool)->bool {
    let item=|i:&Item|valid_item_with_limit(i,revision,limit);
    a.copied_inventory.as_ref().is_none_or(|v|v.iter().all(item))
        && a.conditions.iter().all(|(k,&v)|valid_condition_with_limit(k,v,revision,limit,linear_damage,modern))
        && a.conditions.get(ROOTS_DAMAGE).is_none_or(|_|crate::engine::condition(a,crate::revision50_control_amulets::ROOTS)>0.)
        && a.conditions.get(crate::beckoning_skip::REMAINING).is_none_or(|_|a.conditions.get(crate::beckoning_skip::TAG)==Some(&a.id))
        && a.monster_state.as_ref().is_none_or(|m|
            m.carried_items.as_ref().is_none_or(|v|v.iter().all(item))
            && m.pilot.as_ref().is_none_or(|p|actor_valid(p,revision,limit,linear_damage,modern)))
}
/// O(I+A+C+G+M+J) admission, O(pilot nesting) stack. Visit persisted item homes
/// and raw captured rates, not current floor or source-item identity. Cold save
/// validation additionally traverses serialized temporal payloads on restoration.
pub fn validate_run(r:&Run)->Result<(),String> {
    let rev=r.simulation_revision.value_or(29.);
    let limit=limit(r);
    let linear_damage=r.linear_amulet_damage_birth.value_or(false);
    let modern=alternating(r);
    let item=|i:&Item|valid_item_with_limit(i,rev,limit);
    if !r.inventory.iter().all(item) || !actor_valid(&r.player,rev,limit,linear_damage,modern)
        || !r.initial_player.as_ref().is_none_or(|a|actor_valid(a,rev,limit,linear_damage,modern))
        || !r.actors.values().all(|v|v.iter().all(|a|actor_valid(a,rev,limit,linear_damage,modern)))
        || !r.ground.values().all(|v|v.iter().all(|g|item(&g.item)))
        || !r.remembered_items.as_ref().is_none_or(|m|m.values().all(|v|v.iter().all(|g|item(&g.item))))
        || !r.detected_items.as_ref().is_none_or(|m|m.values().all(|v|v.iter().all(|g|item(&g.item))))
        || !crate::debug_floor::state(r).is_none_or(|s|s.pending.iter().chain(&s.stash).all(|g|item(&g.item))) {
        return Err("Invalid Revision 52 amulet tier or captured periodic rate".into());
    }
    Ok(())
}

#[cfg(test)]
#[path="revision52_amulet_tiers_tests.rs"]
mod tests;
