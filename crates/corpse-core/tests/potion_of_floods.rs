use corpse_core::{self as crate_core, Command, Field, Item, Run, Stats, temporal::Engine};
use corpse_core::revision50_potions::FLOODS;
fn room()->Run {
    let mut r:Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
    r.simulation_revision=50.0.into();r.player.x=10.;r.player.y=10.;
    r.player.hp=100.;r.player.max_hp=100.;r.player.base_max_hp=100.0.into();r.player.energy=100.;
    r.player.stats=Stats{perception:300.,max_energy:100.,..Default::default()};
    r.player.abilities.clear();r.player.active.clear();r.player.conditions.clear();
    r.player.equipment_abilities=Field::Missing;r.player.ability_order=Field::Missing;r.player.ability_reserves=Field::Missing;
    r.inventory.clear();r.history.clear();r.haste_snapshot=Field::Missing;r.future=None;
    let layers:Vec<_>=r.floors.iter().map(|f|f.depth).collect();
    for depth in layers {
        r.actors_at_mut(depth).clear();
        r.ground_at_mut(depth).clear();
    }
    r.next_id=900.;r.phase="normal".to_string().into();
    let f=r.floor_mut().unwrap();f.tiles.fill("floor".into());f.lights.fill(100.);f.seen.fill(true);
    f.doors=Field::Missing;f.portals=Field::Missing;f.non_euclidean=Field::Missing;f.speed_up=Field::Missing;
    f.environment=Field::Missing;f.permanent_fire=Field::Missing;f.hellfire=Field::Missing;f.ice=Field::Missing;f.snow=Field::Missing;
    r
}
fn dose(r:&mut Run) {
    r.inventory.clear();
    r.inventory.push(Item{id:800.,name:"Potion of Floods".into(),kind:"potion".into(),glyph:"!".into(),
        effect:FLOODS.to_owned().into(),..Default::default()});
    assert!(crate_core::potions::apply(r,0,10.,10.,false).unwrap());
}

#[test]
fn potion_of_floods_drink_and_throw_restore_exact_terrain_at_ten_turns() {
    for thrown in [false,true] {
        let mut r=room();
        r.simulation_revision=52.0.into();
        r.offers.clear();
        if thrown {r.player.x=6.;}
        r.inventory.push(Item{id:800.,name:"Potion of Floods".into(),kind:"potion".into(),
            glyph:"!".into(),effect:FLOODS.to_owned().into(),identified:true.into(),..Default::default()});
        assert_eq!(crate_core::revision50_item_knowledge::potion_effect_description(FLOODS,false).unwrap(),
            "When opened, water streams out of the bottle for 10 turns.");
        let w=r.floor().unwrap().width();
        let at=|x,y|->usize{y*w+x};
        for (x,y,tile) in [(9,9,"acid"),(10,8,"lava"),(10,12,"grass"),(10,11,"water")] {
            r.floor_mut().unwrap().tiles[at(x,y)]=tile.into();
        }
        let original=r.floor().unwrap().tiles.clone();
        let mut authored=vec!["rocky earth".to_owned();original.len()];
        authored[at(9,9)]="acid river".to_owned();
        r.floor_mut().unwrap().rooms_first_terrain=authored.into();
        // The adjacent ichor remains visible outside the splash; the covered
        // ichor ignites as ichor before dosing, then acts just like water.
        let mut ichor=vec![0.;original.len()];
        ichor[at(11,10)]=63.;
        ichor[at(13,10)]=100.;
        r.floor_mut().unwrap().ichor=ichor.into();
        crate_core::environment::ignite(&mut r,11.,10.,Some(8.),None).unwrap();
        assert!(r.floor().unwrap().environment.as_ref().unwrap().fire[at(11,10)]>0.);
        let born=r.tick;
        let mut engine=Engine::new(r).unwrap();
        let command=if thrown {Command::Throw{id:800.,x:10.,y:10.}} else {Command::Use{id:800.}};
        engine.dispatch(&command).unwrap();
        assert!(engine.run.inventory.is_empty());
        let f=engine.run.floor().unwrap();
        for y in 8usize..=12 {
            for x in 8usize..=12 {
                let cell=at(x,y);
                let covers=x.abs_diff(10).pow(2)+y.abs_diff(10).pow(2)<=4
                    && !matches!(original[cell].as_str(),"water"|"lava");
                assert_eq!(f.tiles[cell],if covers {"shallow-water"} else {&original[cell]},
                    "thrown={thrown}; ({x},{y})");
            }
        }
        assert_eq!(f.environment.as_ref().unwrap().fire[at(11,10)],0.);
        assert_eq!(f.rooms_first_terrain.as_ref().unwrap()[at(9,9)],"acid river");
        let observation=crate_core::vision::observe_terrain(&engine.run).unwrap();
        assert_eq!(observation.cells[at(9,9)].tile.as_deref(),Some("shallow-water"));
        assert_eq!(observation.cells[at(11,10)].tile.as_deref(),Some("shallow-water"));
        assert!(!observation.cells[at(11,10)].hazards.as_ref().is_some_and(|h| h.ichor.value_or(false)));
        assert!(observation.cells[at(13,10)].hazards.as_ref().is_some_and(|h| h.ichor.value_or(false)));
        let mut reignite=engine.run.clone();
        crate_core::environment::ignite(&mut reignite,11.,10.,Some(8.),None).unwrap();
        assert_eq!(reignite.floor().unwrap().environment.as_ref().unwrap().fire[at(11,10)],0.);

        assert_eq!(observation.cells[at(9,9)].rooms_first_terrain.as_deref(),Some("acid river"));
        let mut probe=engine.run.clone();
        probe.player.x=9.;probe.player.y=9.;
        let hp=probe.player.hp;
        let mut probe=Engine::new(probe).unwrap();
        probe.dispatch(&Command::Wait).unwrap();
        assert!(probe.run.player.hp>=hp,"generated acid cannot damage through shallow water");
        assert_eq!(f.revision50_temporary_terrain.as_ref().unwrap().len(),11);
        assert!(f.revision50_temporary_terrain.as_ref().unwrap().iter().all(|t|t.expires_at==born+10.));
        let save=engine.save().unwrap();
        let mut engine=Engine::load(&save).unwrap();
        while engine.run.tick<born+9. {
            engine.dispatch(&Command::Wait).unwrap();
        }
        assert_eq!(engine.run.tick,born+9.);
        assert_eq!(engine.run.floor().unwrap().tiles[at(9,9)],"shallow-water");
        engine.dispatch(&Command::Wait).unwrap();
        assert_eq!(engine.run.tick,born+10.);
        let f=engine.run.floor().unwrap();
        assert_eq!(f.tiles,original);
        assert_eq!(f.rooms_first_terrain.as_ref().unwrap()[at(9,9)],"acid river");
        let observation=crate_core::vision::observe_terrain(&engine.run).unwrap();
        assert_eq!(observation.cells[at(9,9)].tile.as_deref(),Some("acid"));
        assert!(observation.cells[at(11,10)].hazards.as_ref().is_some_and(|h| h.ichor.value_or(false)));
        assert_eq!(f.ichor.as_ref().unwrap()[at(11,10)],63.);

        assert!(f.revision50_temporary_terrain.is_missing());
        assert_eq!(f.environment.as_ref().unwrap().fire[at(11,10)],0.);
        engine.run.player.x=9.;engine.run.player.y=9.;
        let hp=engine.run.player.hp;
        engine.dispatch(&Command::Wait).unwrap();
        assert!(engine.run.player.hp<hp,"restored generated acid deals damage again");
    }
}

#[test]
fn potion_of_floods_refreshes_overlap_without_resurrecting_water() {
    let mut r=room();r.simulation_revision=52.0.into();
    r.flood_ichor_from=0usize.into();
    let w=r.floor().unwrap().width();
    let acid=10*w+10;
    r.floor_mut().unwrap().tiles[acid]="acid".into();
    let mut ichor=vec![0.;r.floor().unwrap().tiles.len()];
    ichor[acid]=25.;
    r.floor_mut().unwrap().ichor=ichor.into();
    let born=r.tick;
    dose(&mut r);
    r.tick+=4.;
    dose(&mut r);
    let entries=r.floor().unwrap().revision50_temporary_terrain.as_ref().unwrap();
    assert_eq!(entries.len(),13);
    let edit=entries.iter().find(|t|t.cell==acid).unwrap();
    assert_eq!((&*edit.previous,edit.expires_at,edit.covered_ichor),("acid",born+14.,Some(25.)));
    r.tick=born+10.;
    crate_core::revision50_control_amulets::expire_terrain(&mut r);
    assert_eq!(r.floor().unwrap().tiles[acid],"shallow-water");
    r.tick=born+14.;
    crate_core::revision50_control_amulets::expire_terrain(&mut r);
    assert_eq!(r.floor().unwrap().tiles[acid],"acid");
    assert_eq!(r.floor().unwrap().ichor.as_ref().unwrap()[acid],25.);
}

#[test]
fn mercuria_spreads_under_flood_water_without_overwriting_it() {
    let mut r=room();
    r.simulation_revision=52.0.into();
    r.flood_ichor_from=0usize.into();
    let w=r.floor().unwrap().width();
    let at=|x,y| -> usize {y*w+x};
    {
        let f=r.floor_mut().unwrap();
        let mut ichor=vec![0.; f.tiles.len()];
        ichor[at(7,10)]=100.;
        f.ichor=ichor.into();
        f.godbeast_event=crate_core::GodbeastEvent {
            kind:"Mercuria".into(), activated:true.into(), x:7., y:10.,
            ..Default::default()
        }.into();
    }
    let born=r.tick;
    dose(&mut r);
    for _ in 0..5 {
        crate_core::ichor::tick_ichor_revision(r.floor_mut().unwrap(),52.);
    }
    let f=r.floor().unwrap();
    assert_eq!(f.tiles[at(8,10)],"shallow-water");
    assert_eq!(f.tiles[at(10,10)],"shallow-water");
    assert_eq!(f.ichor.as_ref().unwrap()[at(10,10)],0.);
    assert_eq!(f.ichor.as_ref().unwrap()[at(12,10)],0.);
    assert_eq!(f.ichor.as_ref().unwrap()[at(12,9)],0.);
    r.tick=born+10.;
    crate_core::revision50_control_amulets::expire_terrain(&mut r);
    let f=r.floor().unwrap();
    assert_eq!(f.tiles[at(10,10)],"floor");
    assert_eq!(f.ichor.as_ref().unwrap()[at(10,10)],100.);
    assert_eq!(f.ichor.as_ref().unwrap()[at(12,10)],100.);
}

#[test]
fn historical_floods_replay_preserves_ichor_priority_before_live_adoption() {
    use crate_core::replay::{ReplayRecord, ReplaySession};
    let mut initial=room();
    initial.simulation_revision=52.0.into();
    initial.offers.clear();
    let f=initial.floor_mut().unwrap();
    let center=10*f.width()+10;
    let mut ichor=vec![0.; f.tiles.len()];
    ichor[center]=75.;
    f.ichor=ichor.into();
    for id in [800., 801.] {
        initial.inventory.push(Item{id,name:"Potion of Floods".into(),kind:"potion".into(),
            glyph:"!".into(),effect:FLOODS.to_owned().into(),identified:true.into(),..Default::default()});
    }
    let mut old=Engine::new(initial.clone()).unwrap();
    // Simulate a command with a pre-fix journal.
    old.run.flood_ichor_from=Field::Missing;
    old.dispatch(&Command::Use{id:800.}).unwrap();
    assert_eq!(old.run.floor().unwrap().ichor.as_ref().unwrap()[center],75.);
    let mut live=Engine::load(&old.save().unwrap()).unwrap();
    assert_eq!(live.run.flood_ichor_from,Field::Value(1));
    live.dispatch(&Command::Use{id:801.}).unwrap();
    assert_eq!(live.run.floor().unwrap().ichor.as_ref().unwrap()[center],0.);
    let mut replay=ReplaySession::from_initial(initial, ReplayRecord::from_run(&live.run)).unwrap();
    assert!(replay.step().unwrap());
    assert_eq!(replay.engine.run.floor().unwrap().ichor.as_ref().unwrap()[center],75.);
    assert!(replay.step().unwrap());
    assert_eq!(replay.engine.run.floor().unwrap().ichor.as_ref().unwrap()[center],0.);
    assert_eq!(replay.engine.save().unwrap(),live.save().unwrap());
}
