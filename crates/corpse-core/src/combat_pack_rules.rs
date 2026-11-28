//! Versioned Execute and potion rules. A legacy replay never adopts live rules.
use crate::{Field, Run};

pub fn current(r: &Run) -> bool {
    r.simulation_revision.value_or(29.) >= 52. && matches!(r.combat_pack_rules_from, Field::Value(_))
}
pub(crate) fn validate(r: &Run) -> Result<(), String> {
    if !r.combat_pack_rules_from.is_missing()
        && !(r.simulation_revision.value_or(29.) >= 52.
            && matches!(r.combat_pack_rules_from, Field::Value(n) if n <= r.replay.len())) {
        return Err("Invalid Execute and potion command boundary".into());
    }
    Ok(())
}
pub fn admit(r: &mut Run) -> Result<(), String> {
    validate(r)?;
    if r.simulation_revision.value_or(29.) >= 52. && r.combat_pack_rules_from.is_missing() {
        r.combat_pack_rules_from = r.replay.len().into();
    }
    Ok(())
}
pub(crate) fn replay(r: &mut Run, from: &Field<usize>, cursor: usize) {
    if from.as_ref() == Some(&cursor) { r.combat_pack_rules_from = cursor.into(); }
    else if cursor == 0 { r.combat_pack_rules_from = Field::Missing; }
}

#[cfg(test)]
mod tests {
    use crate::{GroundItem, Item};
    #[test]
    fn live_potions_stack_past_ten_and_consume_one_without_bonus_or_dilution() {
        let mut r=crate::startup::create_avatar_run("0-5-11:unlimited-potions").unwrap();
        r.inventory.retain(|i| i.kind!="potion");
        r.player.abilities.extend(["kative-bottomless-pack".into(),"isheilah-tools-of-the-trade".into()]);
        let (x,y,d)=(r.player.x,r.player.y,r.depth);
        for (effect,qty,diluted) in [("energy",24.,false),("energy",37.,false),("energy",2.,true),("healing",9.,false)] {
            let id=r.next_id; r.next_id+=1.;
            let i=Item{id,kind:"potion".into(),name:format!("Potion of {effect}"),effect:effect.to_owned().into(),glyph:"!".into(),
                quantity:qty.into(),identified:true.into(),diluted:diluted.into(),..Default::default()};
            r.ground_at_mut(d).push(GroundItem{x,y,item:i,..Default::default()});
        }
        let cap=crate::inventory::carrying_capacity(&r).unwrap();
        assert_eq!(crate::inventory::collect_underfoot(&mut r,cap).unwrap(),72);
        let stacks:Vec<_>=r.inventory.iter().filter(|i|i.kind=="potion").map(crate::inventory::quantity).collect();
        assert_eq!(stacks,[61.,2.,9.]);
        let index=r.inventory.iter().position(|i|i.kind=="potion").unwrap();
        assert!(crate::potions::apply(&mut r,index,x,y,false).unwrap());
        assert!(!r.inventory[index].diluted.value_or(false));
        assert_eq!(crate::inventory::quantity(&r.inventory[index]),60.);
        assert!(crate::storage::deserialize(&crate::storage::serialize(&r).unwrap()).is_ok());
        assert!(crate::temporal::Snapshot::capture(&r).value().unwrap().get("combatPackRulesFrom").is_some());
    }
}

#[cfg(test)]
#[test]
fn live_wait_on_remains_does_not_stomp_or_reset_the_revival_clock() {
    use crate::Command;
    let mut r=crate::startup::create_avatar_run("0-5-11:no-stomp").unwrap();
    r.offers.clear();
    let depth=r.depth;
    r.actors_at_mut(depth).clear();
    let (x,y,depth)=(r.player.x,r.player.y,r.depth);
    let id=r.next_id;r.next_id+=1.;
    let mut a=crate::population::create_actor_revision("rat",id,x,y,false,52.).unwrap();
    a.id=id;a.x=x;a.y=y;a.dead=true.into();a.hp=0.;a.corpse_age=35.0.into();
    r.actors_at_mut(depth).push(a);
    let out=crate::engine::dispatch(&mut r,&Command::Wait).unwrap();
    assert!(out.took_turn);
    assert_eq!(crate::engine::actor(&r,id).unwrap().corpse_age.value_or(0.),36.);
    assert!(r.log.iter().all(|text|!text.contains("stomp")));
}
