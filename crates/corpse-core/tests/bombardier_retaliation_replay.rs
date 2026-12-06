use corpse_core::{Command, Field, Run, Stats, engine::{actor, condition}, monster_bombardier::DETONATE_READY, replay::{ReplayRecord, ReplaySession}, temporal::Engine};
fn room()->Run {
    let mut r:Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
    r.simulation_revision=52.0.into();r.player.x=13.;r.player.y=10.;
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
    r.offers.clear(); r.next_id=900.;r.phase="normal".to_string().into();
    let f=r.floor_mut().unwrap();f.tiles.fill("floor".into());f.lights.fill(100.);f.seen.fill(true);
    f.doors=Field::Missing;f.portals=Field::Missing;f.non_euclidean=Field::Missing;f.speed_up=Field::Missing;
    f.environment=Field::Missing;f.permanent_fire=Field::Missing;f.hellfire=Field::Missing;f.ice=Field::Missing;f.snow=Field::Missing;
    let mut beetle = corpse_core::population::create_actor_revision("bombardier", 101., 10., 10., false, 52.).unwrap();
    beetle.conditions.insert("poisoned".into(), 10.);
    beetle.conditions.insert("paralyzed".into(), 10.);
    r.actors_at_mut(r.depth).push(beetle);
    r
}

#[test]
fn old_prefix_and_live_retaliation_share_a_seeded_replay_boundary() {
    let initial = room();
    let mut previous = Engine::new(initial.clone()).unwrap();
    previous.run.bombardier_retaliation_from = Field::Missing;
    previous.dispatch(&Command::Wait).unwrap();
    assert_eq!(condition(actor(&previous.run, 101.).unwrap(), DETONATE_READY), 0.);
    assert_eq!(previous.run.player.hp, 100.);
    let mut live = Engine::load(&previous.save().unwrap()).unwrap();
    assert_eq!(live.run.bombardier_retaliation_from, Field::Value(1));
    live.dispatch(&Command::Wait).unwrap();
    let armed_until = condition(actor(&live.run, 101.).unwrap(), DETONATE_READY);
    assert_eq!(armed_until, live.run.tick + 50.);
    assert!(live.run.player.hp <= 50.);
    let mut resumed = Engine::load(&live.save().unwrap()).unwrap();
    resumed.dispatch(&Command::Wait).unwrap();
    assert_eq!(condition(actor(&resumed.run, 101.).unwrap(), DETONATE_READY), armed_until);
    let mut replay = ReplaySession::from_initial(initial, ReplayRecord::from_run(&resumed.run)).unwrap();
    assert!(replay.step().unwrap());
    assert_eq!(replay.engine.run.player.hp, 100.);
    assert!(replay.step().unwrap());
    assert_eq!(replay.engine.run.player.hp, live.run.player.hp);
    assert!(replay.step().unwrap());
    assert_eq!(replay.engine.save().unwrap(), resumed.save().unwrap());
}
