use corpse_core::{
    ActorLastSeen, Command, Field, Item, Run, enemy_traits::FORCEFUL_EXHALATION_READY, engine,
    monster_spells::{BLOOD_WREST_READY, HEMOPHILIA_READY},
    temporal::Engine,
};

fn room(species: &str, player_x: f64) -> (Engine, f64) {
    let mut run=corpse_core::startup::create_avatar_run("10-03-09:enemy-cooldown-admission").unwrap();
    run.tick = 1564.;
    run.player.x=player_x;run.player.y=10.;run.player.stats.perception=300.;
    run.player.hp=1000.;run.player.max_hp=1000.;run.player.base_max_hp=1000.0.into();
    run.player.abilities.clear();run.player.active.clear();run.player.conditions.clear();
    run.inventory.clear();run.offers.clear();run.phase="normal".to_string().into();
    let depth=run.depth;
    run.actors_at_mut(depth).clear();run.ground_at_mut(depth).clear();
    let floor=run.floor_mut().unwrap();
    for tile in &mut floor.tiles { if !matches!(tile.as_str(),"pit"|"up"|"down") { *tile="floor".into(); } } floor.lights.fill(100.);
    floor.doors=Field::Missing;floor.environment=Field::Missing;floor.vents=Field::Missing;
    floor.portals=Field::Missing;floor.non_euclidean=Field::Missing;floor.speed_up=Field::Missing;
    let id=run.next_id;run.next_id+=1.;
    let mut enemy=corpse_core::population::create_actor_revision(species,id,10.,10.,false,52.).unwrap();
    enemy.state="hunting".into();
    enemy.last_seen=ActorLastSeen{x:player_x,y:10.}.into();
    enemy.conditions.insert("targetId".into(),run.player.id);
    enemy.hp=1000.;enemy.max_hp=1000.;enemy.base_max_hp=1000.0.into();
    enemy.stats.perception=300.;enemy.energy=50.;
    run.actors_at_mut(depth).push(enemy);
    (Engine::new(run).unwrap(),id)
}

fn cooldown(run: &Run, id: f64, key: &str) -> f64 {
    engine::actor(run,id).unwrap().conditions.get(key).copied().unwrap_or(0.)
}

fn usable_checkpoint(engine: &Engine, id: f64, key: &str, ready_at: f64) {
    assert_eq!(cooldown(&engine.run,id,key),ready_at,"cast must write its real deadline");
    engine::validate_supported(&engine.run).expect("cast state must admit the next command");
    let raw=engine.save().unwrap();
    let parsed=corpse_core::storage::deserialize(&raw).unwrap();
    assert_eq!(cooldown(&parsed,id,key),ready_at);
    for cmd in [Command::Move {dx:0.,dy:1.},Command::Wait,Command::Pickup] {
        let mut live=Engine::load(&raw).unwrap();
        assert_eq!(cooldown(&live.run,id,key),ready_at);
        live.dispatch(&cmd).unwrap_or_else(|e|panic!("{cmd:?} rejected a cooldown written by the game: {e}"));
        assert_eq!(cooldown(&live.run,id,key),ready_at,"reload must not erase or extend cooldown");
        let mut journal=Engine::load_replay_checkpoint(&raw).unwrap();
        journal.dispatch(&cmd).unwrap();
        assert_eq!(cooldown(&journal.run,id,key),ready_at);
    }
}

#[test]
fn live_gassers_exhale_after_composite_bow_and_remain_playable() {
    for species in ["pale:Breather","pale:Greater Breather"] {
        let (mut engine,id)=room(species,15.);
        let bow=engine.run.next_id;engine.run.next_id+=2.;
        let mut item=corpse_core::equipment::make_equipment("Composite bow",bow).unwrap();
        item.equipped="hand1".to_string().into();
        engine.run.inventory.push(item);
        engine.run.inventory.push(Item{id:bow+1.,kind:"ammo".into(),effect:"arrows".to_string().into(),
            quantity:3.0.into(),..Default::default()});
        assert!(engine.dispatch(&Command::Shoot{id:bow,x:10.,y:10.}).unwrap().took_turn);
        assert_eq!(engine.run.tick,1565.);
        usable_checkpoint(&engine,id,FORCEFUL_EXHALATION_READY,1573.);
    }
}

#[test]
fn live_hemomancer_casts_each_independent_spell_and_remains_playable() {
    for (player_x,key) in [(15., BLOOD_WREST_READY),(11., HEMOPHILIA_READY)] {
        let (mut engine,id)=room("hemogoblin-bloodmancer",player_x);
        assert!(engine.dispatch(&Command::Wait).unwrap().took_turn);
        assert_eq!(engine.run.tick,1565.);
        usable_checkpoint(&engine,id,key,1569.);
    }
}
