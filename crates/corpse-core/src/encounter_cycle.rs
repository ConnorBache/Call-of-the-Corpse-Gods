//! Birth-versioned five-floor encounter plan; map placement remains shared.
use crate::{Actor, Field, Floor, Item, Run, population::{self, HordePlan, HordeSpawn}};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

pub const SLOTS: usize = 9;
pub(crate) const REWARD: &str = "encounterCycleHeartBlessings";
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role { Minion, Miniboss }
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub id: String,
    pub members: Vec<String>,
    pub role: Role,
    pub band: u32,
    pub reveal: u32,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Roster { pub version: u32, pub entries: Vec<Entry> }

pub fn current(r: &Run) -> bool {
    r.simulation_revision.value_or(29.) == 52. && r.encounter_cycle_birth == Field::Value(true)
}
pub(crate) fn density_enabled(r: &Run) -> bool {
    current(r) && crate::apollyon::current(r) && r.encounter_density_birth == Field::Value(true)
}
pub(crate) fn population_target(floor: u32) -> usize {
    match floor {
        1..=3 => 8,
        4..=11 => floor as usize + 8,
        12..=20 => 20,
        21..=29 => 30,
        _ => 35,
    }
}
pub(crate) fn counted_monster(a: &Actor) -> bool {
    a.hp > 0. && !a.dead.value_or(false) && !crate::dreamwalking::is_nightmare(a)
        && !crate::ahvamitt::is_actor(a)
        && a.creature_kind.as_ref().is_none_or(|kind| kind != "sphinx")
        && a.name != "Sphinx"
}
pub(crate) fn validate(r: &Run) -> Result<(), String> {
    if !r.encounter_density_birth.is_missing() && !density_enabled(r) {
        return Err("Invalid encounter density birth policy".into());
    }
    if !r.encounter_cycle_birth.is_missing() && (!current(r) || !crate::fast_mode::compressed(r)) {
        return Err("Invalid encounter cycle birth policy".into());
    }
    Ok(())
}
impl Entry {
    fn introduced(&self) -> u32 { (self.band - 1) * 5 + self.reveal }
    pub fn miniboss_on(&self, floor: u32) -> bool {
        self.role == Role::Miniboss && self.introduced() == floor
    }
    pub fn tier_on(&self, floor: u32) -> Option<usize> {
        let awake = self.introduced() + u32::from(self.role == Role::Miniboss);
        if floor < awake { return None; }
        let tier = (floor / 5 - awake / 5 + 1) as usize;
        (tier <= 3).then_some(tier)
    }
}
struct Prepared { entry: Entry, wet: bool, banshees: usize, reward: f64 }
fn roster() -> &'static Result<Vec<Prepared>, String> {
    static CATALOG: OnceLock<Result<Vec<Prepared>, String>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let cfg: Roster = serde_json::from_str(include_str!("../catalog/encounter-cycle-v1.json"))
            .map_err(|e| e.to_string())?;
        prepare(cfg)
    })
}
fn prepare(cfg: Roster) -> Result<Vec<Prepared>, String> {
    if cfg.version != 1 || !(1..=600).contains(&cfg.entries.len()) {
        return Err("Invalid encounter roster size/version".into());
    }
    let mut ids=std::collections::HashSet::new();
    let mut output=Vec::new();
    for e in cfg.entries {
        if e.id.is_empty() || !ids.insert(e.id.clone()) || !(1..=8).contains(&e.band)
            || !(1..=12).contains(&e.members.len())
            || match e.role { Role::Miniboss=>e.reveal!=4,
                Role::Minion=>!(e.band==1 && e.reveal==1 || (3..=5).contains(&e.reveal)) }
        { return Err(format!("Invalid encounter recipe {}",e.id)); }
        let wet=e.members.iter().filter(|k| population::catalog().aquatic.get(*k)==Some(&true)).count();
        let banshees=e.members.iter().filter(|k|*k=="banshee").count();
        let dryads=e.members.iter().filter(|k|*k=="dryad").count();
        if (wet!=0 && wet!=e.members.len())
            || banshees > 1 || (e.role==Role::Miniboss && (wet>0 || banshees>0))
            || (dryads>0 && (dryads>1 || e.members.len()==1))
        { return Err(format!("Incompatible habitat or one-per-floor limit in {}",e.id)); }
        let mut sum=0.;
        let mut bears_heart=false;
        for k in &e.members {
            let pairs=&population::catalog().pairs;
            if k=="sphinx" || (pairs.contains_key(k) || pairs.values().any(|v|v==k))
                && (e.members.len()!=2 || pairs.get(&e.members[0])!=Some(&e.members[1])) {
                return Err(format!("{} requires its authored setup/companion",k));
            }
            population::creature_danger(k,1.)?;
            let a=population::create_actor_revision(k,1.,0.,0.,false,52.)?;
            if !a.heartless.value_or(false) {
                sum+=crate::inventory::heart_for_revision(&a,1.,52.).map_err(|e|e.0)?.exp.value_or(0.);
                bears_heart=true;
            }
        }
        if !bears_heart {return Err(format!("{} needs a heart-bearing member",e.id));}
        output.push(Prepared{ entry:e,wet:wet>0,banshees,reward:sum });
    }
    for floor in 1..=40 {
        let introduced=output.iter().filter(|e|e.entry.miniboss_on(floor)).count();
        if introduced!=usize::from(floor%5==4) {
            return Err(format!("Floor {floor} must introduce exactly one miniboss if fourth in its stretch"));
        }
        let mut count=0;
        for t in 1..=3 {
            let mut tier=output.iter().filter(|e|e.entry.tier_on(floor)==Some(t)).peekable();
            if tier.peek().is_none() {continue;}
            count+=1;
            if !tier.any(|e|!e.wet && e.banshees==0) {
                return Err(format!("Floor {floor}, tier {t} needs a land recipe without a Banshee"));
            }
        }
        if count==0 {return Err(format!("Floor {floor} has no active ordinary minions"));}
    }
    Ok(output)
}
pub(crate) struct CyclePlan {
    pub plan: HordePlan,
    rewards: Vec<f64>,
}
/// On a new floor: O(R + S*R + machine-plan + habitat), O(R+S+map) scratch.
pub(crate) fn plan(r: &Run, f: &Floor, scripted_hint: Option<usize>) -> Result<CyclePlan,String> {
    let entries=roster().as_ref().map_err(Clone::clone)?;
    let floor=crate::fast_mode::display_depth(r,f.depth) as u32;
    let (water,mut banshee,machines)=population::cycle_candidates(f,52.)?;
    let limited = density_enabled(r);
    let legacy_rewards = !r.danger_hearts_birth.value_or(false);
    let mut remaining = if limited {
        // Count reserved living setup occupants, bosses and the fixed nest population.
        // The first attempt cannot know the precise Verdania or optional Corn chamber count.
        let fixed = machines + usize::from(floor == 20)
            + usize::from(f.godbeast_event.as_ref().is_some_and(|e| e.kind == "Zillennia"))
            + f.pocket_biomes.as_ref().into_iter().flatten()
                .filter(|b| b.theme == "saidribee-nest").map(|b| 1 + b.inhabitants.len()).sum::<usize>();
        let guard = usize::from(!r.veridian_sap_harvested.value_or(false)
            && f.godbeast_event.as_ref().is_some_and(|e| e.kind == "Veridian")) * 3;
        population_target(floor).saturating_sub(scripted_hint.unwrap_or(fixed + guard))
    } else { 0 };
    let mut rng=population::population_random(&format!("{}:floor:{}:encounter-cycle",r.seed,f.depth));
    let mut hordes=Vec::new();
    let mut rewards=Vec::new();
    let bonus_boss=entries.iter().find(|e|e.entry.miniboss_on(floor));
    let active: Vec<_>=(1..=3).filter_map(|tier| {
        let candidates: Vec<_>=entries.iter().filter(|e|e.entry.tier_on(floor)==Some(tier)).collect();
        (!candidates.is_empty()).then_some(candidates)
    }).collect();
    let mut add=|p:&Prepared,value:f64,awake:bool|{
        hordes.push(HordeSpawn{kinds:p.entry.members.clone(),always_awake:if awake {true.into()} else {Field::Missing}});
        if legacy_rewards { rewards.push(value); }
    };
    if let Some(p)=bonus_boss {
        let payout = if legacy_rewards {
            entries.iter().filter(|e|e.entry.tier_on(floor+1)==Some(1))
                .map(|e|e.reward).fold(p.reward,f64::max)
        } else { 0. };
        add(p,payout,true);
        remaining = remaining.saturating_sub(p.entry.members.len());
    }
    let mut n = 0;
    while if limited { remaining > 0 } else { n < SLOTS } {
        // Rotate tiers as before. A full pack must fit the remaining individual
        // quota; skip to another tier only when no recipe fits the current one.
        let mut picked = None;
        for advance in 0..active.len() {
            let pool = &active[(floor as usize + n + advance) % active.len()];
            let legal: Vec<_> = pool.iter().filter(|e| (!e.wet || water) && banshee + e.banshees <= 1
                && (!limited || e.entry.members.len() <= remaining)).collect();
            if !legal.is_empty() {
                let prize = if legacy_rewards {
                    pool.iter().map(|e|e.reward).fold(0.,f64::max)
                } else { 0. };
                let chosen = legal[rng.integer(0, legal.len() as i32 - 1) as usize];
                picked = Some((chosen, prize, advance));
                break;
            }
        }
        let Some((chosen, payout, advance)) = picked else { break };
        banshee += chosen.banshees;
        remaining = remaining.saturating_sub(chosen.entry.members.len());
        add(chosen,payout,false);
        n += advance + 1;
    }
    Ok(CyclePlan{plan:HordePlan{hordes},rewards})
}
/// Raise the leader's heart (or first heart-bearing follower) by the whole
/// shortfall, so grouping never dilutes the tier's total reward.
pub(crate) fn apply_rewards(plan:&CyclePlan, actors:&mut [Actor]) -> Result<(), String> {
    let mut begin=0usize;
    for (h, &target) in plan.plan.hordes.iter().zip(&plan.rewards) {
        let end=begin+h.kinds.len();
        let group=&mut actors[begin..end];
        let mut actual=0.;
        let mut recipient=None;
        for (idx,a) in group.iter().enumerate().filter(|(_,a)|!a.heartless.value_or(false)) {
            let exp=crate::inventory::heart_for_revision(a,1.,52.).map_err(|e|e.0)?.exp.value_or(0.);
            if recipient.is_none() {recipient=Some((idx,exp));}
            actual+=exp;
        }
        if actual>target {return Err("Encounter reward exceeds its tier's target".into());}
        if let Some((idx,exp))=recipient {
            if target>actual {group[idx].conditions.insert(REWARD.into(),exp+target-actual);}
        } else {return Err("An encounter spawned without an eligible heart".into());}
        begin=end;
    }
    Ok(())
}
pub(crate) fn apply_heart_reward(r:&Run,a:&Actor,heart:&mut Item) {
    if current(r) {if let Some(&amount)=a.conditions.get(REWARD) {heart.exp=amount.into();}}
}

#[cfg(test)]
mod tests {
    use super::*;
    fn band_entry(id:&str)->&'static Entry {
        &roster().as_ref().unwrap().iter().find(|e| e.entry.id==id).unwrap().entry
    }
    #[test]
    fn encounter_cycle_promotes_the_miniboss_and_ages_out_old_rosters() {
        let a=band_entry("bear");
        assert!(a.miniboss_on(4));
        assert_eq!((a.tier_on(4),a.tier_on(5),a.tier_on(10),a.tier_on(15),a.tier_on(20)),
            (None,Some(1),Some(2),Some(3),None));
        let starter=band_entry("rats");
        assert_eq!((starter.tier_on(1),starter.tier_on(5),starter.tier_on(10),starter.tier_on(15)),
            (Some(1),Some(2),Some(3),None));
        let newcomer=band_entry("dryad-and-guard");
        assert_eq!((newcomer.tier_on(7),newcomer.tier_on(8),newcomer.tier_on(10)),
            (None,Some(1),Some(2)));
        assert!(band_entry("dragon").miniboss_on(39));
    }
    #[test]
    fn encounter_cycle_draft_validates_rewards_and_second_floor_generation() {
        let live=crate::startup::create_avatar_run("0-5-11:encounter-cycle-start").unwrap();
        let mut legacy=crate::replay::ReplayRecord::from_run(&live);
        legacy.encounter_density_birth=Field::Missing;
        legacy.danger_hearts_birth=Field::Missing;
        let r=crate::replay::ReplaySession::create(legacy,false).unwrap().engine.run;
        assert!(current(&r));
        for f in &r.floors {
            let p=plan(&r,f,None).unwrap();
            assert_eq!(p.plan.hordes.len(),SLOTS);
            let records: Vec<_>=f.encounters.as_ref().unwrap().iter()
                .filter(|e|e.kind.as_ref().is_some_and(|k| k=="horde")).collect();
            assert_eq!(records.len(),SLOTS);
            for (record,&reward) in records.iter().zip(&p.rewards) {
                let mut sum=0.;
                for id in &record.actor_ids {
                    let a=r.actors_at(f.depth).iter().find(|a|a.id==*id).unwrap();
                    if a.heartless.value_or(false) {continue;}
                    let mut i=crate::inventory::heart_for_revision(a,1.,52.).unwrap();
                    apply_heart_reward(&r,a,&mut i);
                    sum+=i.exp.value_or(0.);
                }
                assert_eq!(sum,reward);
            }
        }
    }
    #[test]
    fn encounter_density_new_birth_and_seed_roundtrip() {
        let seed = "0-5-11:density-test";
        let r = crate::startup::create_avatar_run(seed).unwrap();
        assert!(density_enabled(&r));
        let record = crate::replay::ReplayRecord::from_run(&r);
        let replay = crate::replay::ReplaySession::create(record, false).unwrap();
        for f in &r.floors {
            assert_eq!(r.actors_at(f.depth), replay.engine.run.actors_at(f.depth));
        }
        for (seed, limit) in [(seed,4), ("2-3-9:density-habitat",3), ("1-7-10:density-openings",3)] {
            let mut r = crate::startup::create_avatar_run(seed).unwrap();
            crate::startup::ensure_floors(&mut r, limit).unwrap();
            for f in &r.floors {
                let actors = r.actors_at(f.depth);
                let count = actors.iter().filter(|a| counted_monster(a)).count();
                assert_eq!(count, population_target(f.depth as u32), "seed {seed}, floor {}", f.depth);
                let mut seen = std::collections::HashSet::new();
                for record in f.encounters.as_ref().unwrap().iter().filter(|e|
                    e.kind.as_ref().is_some_and(|k| k == "horde")) {
                    let members: Vec<_> = record.actor_ids.iter().map(|id| {
                        assert!(seen.insert(id.to_bits()));
                        actors.iter().find(|a| a.id == *id).unwrap()
                    }).collect();
                    assert!(!members.is_empty());
                    let mut hearts = 0.;
                    for a in &members {
                        if !a.heartless.value_or(false) {
                            assert!(!a.conditions.contains_key(REWARD));
                            let heart = crate::inventory::dropped_heart(&r, a, 1.).unwrap();
                            hearts += heart.exp.value_or(0.);
                        }
                    }
                    assert!(hearts > 0.);
                }
            }
        }
        assert_eq!((population_target(11), population_target(12), population_target(20),
            population_target(21), population_target(29), population_target(30), population_target(40)),
            (19,20,20,30,30,35,35));
    }
    #[test]
    #[ignore = "full route generation and individual population census"]
    fn encounter_cycle_full_roster_census() {
        let mut r=crate::startup::create_avatar_run("0-5-11:encounter-cycle-census").unwrap();
        crate::startup::ensure_floors(&mut r,40).unwrap();
        assert_eq!(r.floors.len(),40);
        for f in &r.floors {
            let floor=crate::fast_mode::display_depth(&r,f.depth) as u32;
            let observed = r.actors_at(f.depth).iter().filter(|a| counted_monster(a)).count();
            eprintln!("encounter population floor={floor} target={} actual={observed}", population_target(floor));
            assert_eq!(observed, population_target(floor), "floor {floor}");
            for a in r.actors_at(f.depth).iter().filter(|a| a.hp > 0. && !a.heartless.value_or(false)
                && !crate::dreamwalking::is_nightmare(a) && !crate::ahvamitt::is_actor(a)) {
                assert!(!a.conditions.contains_key(REWARD));
                let heart = crate::inventory::dropped_heart(&r, a, 0.)
                    .unwrap_or_else(|e| panic!("floor {floor}, {}: {e:?}", a.name));
                assert!(heart.exp.value_or(0.) > 0.);
            }
            if floor % 5 == 4 {
                let boss = roster().as_ref().unwrap().iter().find(|e| e.entry.miniboss_on(floor)).unwrap();
                assert!(r.actors_at(f.depth).iter().any(|a| a.creature_kind.as_ref() == Some(&boss.entry.members[0])),
                    "missing debut miniboss on floor {floor}");
            }
        }
    }
}
