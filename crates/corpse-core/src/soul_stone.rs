//! Shared energy passive; the legacy Tinker slot retains its historical ID.
use crate::{Actor, Field, Run};

pub const ID: &str = "kative-tinker";
pub const CAPACITY: f64 = 50.;
pub const KEY: &str = "soulStoneEnergy";

pub fn current(run: &Run) -> bool {
    run.simulation_revision.value_or(29.) >= 52. && matches!(run.soul_stone_from, Field::Value(_))
}

pub fn overflow_current(run: &Run) -> bool {
    current(run) && matches!(run.soul_stone_overflow_from, Field::Value(_))
}

pub(crate) fn valid_overflow_boundary(from: &Field<usize>, soul: &Field<usize>, count: usize) -> bool {
    from.is_missing() || matches!((from,soul),(Field::Value(n),Field::Value(old)) if old<=n && *n<=count)
}

pub(crate) fn validate(run: &Run) -> Result<(), String> {
    if !valid_overflow_boundary(&run.soul_stone_overflow_from,&run.soul_stone_from,run.replay.len()) {
        return Err("Invalid Soul Stone overflow command boundary".into());
    }
    if !run.soul_stone_from.is_missing() && (run.simulation_revision.value_or(29.) < 52.
        || run.soul_stone_from.as_ref().is_some_and(|&n| n > run.replay.len())) {
        return Err("Invalid Soul Stone command boundary".into());
    }
    Ok(())
}

pub fn admit_current(run: &mut Run) -> Result<(), String> {
    validate(run)?;
    if run.simulation_revision.value_or(29.) >= 52. && run.soul_stone_from.is_missing() {
        run.soul_stone_from = run.replay.len().into();
        run.player.active.retain(|id| id != ID);
    }
    if current(run) && run.soul_stone_overflow_from.is_missing() {
        run.soul_stone_overflow_from=run.replay.len().into();
    }
    Ok(())
}

pub(crate) fn apply_replay_policy(run: &mut Run, from: &Field<usize>, cursor: usize) {
    if run.simulation_revision.value_or(29.) < 52. { return; }
    if from.as_ref() == Some(&cursor) {
        run.soul_stone_from = cursor.into();
        run.player.active.retain(|id| id != ID);
    } else if cursor == 0 {
        run.soul_stone_from = Field::Null;
    }
}

pub(crate) fn apply_overflow_replay_policy(run:&mut Run, from:&Field<usize>, cursor:usize) {
    if from.as_ref()==Some(&cursor) {run.soul_stone_overflow_from=cursor.into();}
    else if cursor==0 {run.soul_stone_overflow_from=Field::Missing;}
}

pub fn owned(r: &Run, actor: &Actor) -> bool {
    current(r) && actor.abilities.iter().any(|id| id == ID)
}

pub fn energy(r: &Run, actor: &Actor) -> f64 {
    if !owned(r, actor) { return 0.; }
    actor.conditions.get(KEY).copied().unwrap_or(CAPACITY)
}

pub(crate) fn write(actor: &mut Actor, remaining: f64) {
    actor.conditions.insert(KEY.into(), remaining);
}

/// Credit a finite reserve gain and return how much was actually taken.
fn replenish(r: &mut Run, id: f64, amount: f64) -> f64 {
    if !(amount > 0. && amount.is_finite()) { return 0.; }
    let Some(actor) = crate::engine::actor(r, id) else { return 0.; };
    if !owned(r, actor) { return 0.; }
    let before = energy(r, actor);
    let after = (before + amount).min(CAPACITY);
    if before != after {
        write(crate::engine::actor_mut_trusted(r, id).unwrap(), after);
    }
    after-before
}

/// Fixed gains pay the main pool's deficit before the reserve can take any.
pub(crate) fn replenish_overflow(r:&mut Run,id:f64,gain:f64,main_before:f64,main_cap:f64)->f64 {
    let available=if overflow_current(r) {(gain-(main_cap-main_before).max(0.)).max(0.)} else {gain};
    replenish(r,id,available)
}

/// Full-restore effects have no fixed main-energy amount. Recharge their
/// authored reserve amount only when they have finished filling main energy.
pub(crate) fn replenish_after_full_restore(r:&mut Run,id:f64,gain:f64,main_cap:f64) {
    if !overflow_current(r) || crate::engine::actor(r,id).is_some_and(|a|a.energy>=main_cap) {
        replenish(r,id,gain);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Item, revision50_ability_energy as abilities, revision50_amulets as amulets};
    const SPELL: &str = "numo-all-knowing";

    fn fixture() -> Run {
        let mut r: Run = serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision = 52.0.into();
        r.soul_stone_from = 0usize.into();
        r.player.abilities = vec![ID.into(), SPELL.into()];
        r.player.energy = 10.;
        abilities::initialize_reserve(&mut r.player, SPELL, 10., 10.).unwrap();
        r
    }

    #[test]
    fn soul_stone_funds_abilities_and_amulets_before_main_energy() {
        let mut r = fixture();
        let p = r.player.id;
        assert!(abilities::spend(&mut r, p, SPELL, 35.));
        assert_eq!(r.player.ability_reserves.as_ref().unwrap()[SPELL].energy, 0.);
        assert_eq!(energy(&r, &r.player), 25.);
        assert_eq!(r.player.energy, 10.);
        assert!(!abilities::spend(&mut r, p, SPELL, 36.));
        assert_eq!((energy(&r, &r.player), r.player.energy), (25., 10.));

        let mut item = Item { id: 912., kind: "amulet".into(), name: "Firebolt Amulet".into(),
            effect: "firebolt".to_string().into(), ..Default::default() };
        amulets::initialize_item_for_revision(&mut item, 52.).unwrap();
        r.inventory.push(item);
        let spec = amulets::AmuletSpec { capacity: 10., activation_cost: 39. };
        let paid = amulets::plan_item_activation(&r, 912., Some(&spec)).unwrap();
        assert_eq!(paid.amulet_energy_spent(), 10.);
        assert_eq!(paid.player_energy_spent(), 4.);
        replenish(&mut r, p, 1.);
        assert!(amulets::commit_item_activation(&mut r, 912., &paid, Some(&spec)).is_err());
        assert_eq!(r.player.energy, 10.);
        let paid = amulets::plan_item_activation(&r, 912., Some(&spec)).unwrap();
        amulets::commit_item_activation(&mut r, 912., &paid, Some(&spec)).unwrap();
        assert_eq!((energy(&r, &r.player), r.player.energy), (0., 7.));
    }

    #[test]
    fn restorative_item_works_at_full_main_energy_and_charge_round_trips() {
        let mut r = fixture();
        write(&mut r.player, 8.);
        r.player.energy = crate::combat::effective_stats(&r, &r.player).max_energy;
        let full = r.player.energy;
        r.inventory.push(Item { id: 900., kind: "potion".into(), name: "Energy".into(),
            effect: "energy".to_string().into(), diluted: true.into(), ..Default::default() });
        let (x,y) = (r.player.x,r.player.y);
        let index = r.inventory.len() - 1;
        assert!(crate::potions::apply(&mut r, index, x, y, false).unwrap());
        assert_eq!(r.player.energy, full);
        assert_eq!(energy(&r, &r.player), 33.);
        let raw = serde_json::to_vec(&r).unwrap();
        let restored: Run = serde_json::from_slice(&raw).unwrap();
        assert_eq!(energy(&restored, &restored.player), 33.);
        assert!(crate::royal_honey::eat(&mut r));
        assert_eq!(energy(&r, &r.player), CAPACITY);
    }

    #[test]
    fn restorative_items_pay_the_main_deficit_before_recharging_soul_stone() {
        let mut r=fixture();
        r.soul_stone_overflow_from=0usize.into();
        let cap=crate::combat::effective_stats(&r,&r.player).max_energy;
        let drink=|r:&mut Run,effect:&str,diluted| {
            let index=r.inventory.len();
            r.inventory.push(Item{id:900.,kind:"potion".into(),name:effect.into(),
                effect:effect.to_string().into(),diluted:crate::Field::Value(diluted),..Default::default()});
            let (x,y)=(r.player.x,r.player.y);
            assert!(crate::potions::apply(r,index,x,y,false).unwrap());
        };
        write(&mut r.player,3.);
        for (before,expected_main,expected_stone) in [
            (cap-30.,cap-5.,3.),(cap-25.,cap,3.),(cap-15.,cap,13.),(cap,cap,38.)
        ] {
            r.player.energy=before;
            drink(&mut r,"energy",true);
            assert_eq!((r.player.energy,energy(&r,&r.player)),(expected_main,expected_stone));
        }
        r.player.energy=cap-30.;
        drink(&mut r,"Veridian Sap",true);
        assert_eq!((r.player.energy,energy(&r,&r.player)),(cap-15.,38.));
        drink(&mut r,"Veridian Sap",false);
        assert_eq!((r.player.energy,energy(&r,&r.player)),(cap,50.));
        r.player.energy=0.;write(&mut r.player,0.);
        assert!(crate::royal_honey::eat(&mut r));
        assert_eq!((r.player.energy,energy(&r,&r.player)),(cap,50.));
    }

    #[test]
    fn a_heart_does_not_duplicate_overflow_under_boundless_hunger() {
        let mut r=fixture();
        r.soul_stone_overflow_from=0usize.into();
        r.player.abilities.push("grisha-boundless-hunger".into());
        let cap=crate::combat::effective_stats(&r,&r.player).max_energy;
        r.player.energy=cap-10.;
        write(&mut r.player,45.);
        r.inventory.push(Item{id:901.,kind:"heart".into(),name:"Rat heart".into(),energy:20.0.into(),..Default::default()});
        assert_eq!(crate::inventory::command(&mut r,&crate::Command::Use{id:901.}).unwrap(),Some(true));
        assert_eq!((r.player.energy,energy(&r,&r.player)),(cap+5.,50.));
    }

    #[test]
    fn overflow_changes_only_commands_after_the_live_boundary() {
        let mut r=fixture();
        r.replay.push(crate::Command::Rally{x:r.player.x,y:r.player.y});
        let boundary=1usize.into();
        apply_overflow_replay_policy(&mut r,&boundary,0);
        write(&mut r.player,0.);
        let id=r.player.id;
        assert_eq!(replenish_overflow(&mut r,id,10.,20.,100.),10.);
        apply_overflow_replay_policy(&mut r,&boundary,1);
        assert_eq!(replenish_overflow(&mut r,id,10.,95.,100.),5.);
        assert_eq!(energy(&r,&r.player),15.);
        assert!(crate::progression::definition_for_run(&r,ID).unwrap().description.ends_with("Any excess energy restoration recharges the Soul Stone."));
    }

    #[test]
    fn historical_prefix_keeps_tinker_and_adopts_full_soul_stone_at_boundary() {
        let mut r = fixture();
        r.replay.push(crate::Command::Rally { x: r.player.x, y: r.player.y });
        let boundary = 1usize.into();
        apply_replay_policy(&mut r, &boundary, 0);
        assert_eq!(crate::progression::definition_for_run(&r, ID).unwrap().name, "Tinker");
        assert_eq!(energy(&r, &r.player), 0.);
        apply_replay_policy(&mut r, &boundary, 1);
        assert_eq!(crate::progression::definition_for_run(&r, ID).unwrap().name, "Soul Stone");
        assert_eq!(energy(&r, &r.player), CAPACITY);
        assert!(!crate::tinker::activate(&mut r,None).unwrap());
    }
}
