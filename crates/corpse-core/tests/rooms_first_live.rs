//! Native bridge regression: real shipped planner and directed map fixtures.
use corpse_core::{Field,Floor,rooms_first::Link};


#[test]
fn directional_wrongspace_and_paired_speed_up_are_playable_without_legacy_generation() {
    let mut f = Floor {
        width:4.0.into(), height:4.0.into(),
        tiles:vec!["floor".into();16],
        rooms_first_links:vec![
            Link {at:0,to:Some(7),group:1,speed:false},
            Link {at:2,to:Some(3),group:2,speed:true},
            Link {at:3,to:Some(2),group:2,speed:true},
            Link {at:7,to:Some(8),group:1,speed:false},
            Link {at:8,to:Some(0),group:1,speed:false},
        ].into(), ..Default::default()
    };
    for at in [0,7,8] {f.tiles[at]="wrongspace".into();}
    for at in [2,3] {f.tiles[at]="speed-up".into();}
    assert_eq!(corpse_core::portals::walking_exits(&f,4,0),vec![7]);
    assert_eq!(corpse_core::portals::walking_exits(&f,5,2),vec![3]);
    assert_eq!(corpse_core::portals::walking_exits(&f,2,3),vec![3]);
    assert_eq!(corpse_core::portals::aliases(&f,0),vec![0]);
    assert_eq!(corpse_core::portals::aliases(&f,2),vec![2,3]);
    f.tiles[7]="chasm".into();
    assert_eq!(corpse_core::portals::walking_exits(&f,4,0),vec![0]);
}

#[test]
#[ignore = "requires the bundled (or explicitly configured) rooms-first runtime"]
fn bundled_planner_round_trip_reproduces_seed_and_floor_history() -> Result<(), String> {
    let seed = "0-1-2:4";
    let a = corpse_core::startup::create_avatar_run_rooms_first(seed)?;
    let b = corpse_core::startup::create_avatar_run_rooms_first(seed)?;
    assert_eq!(a.rooms_first_birth, Field::Value(true));
    assert_eq!(a.rooms_first_native_birth, Field::Missing);
    assert_eq!(a.floors, b.floors);
    assert_eq!(a.ground, b.ground);
    corpse_core::storage::validate(&a).map_err(|e|e.to_string())?;
    let saved = corpse_core::storage::serialize(&a).map_err(|e|e.to_string())?;
    assert!(saved.contains("\"roomsFirstBirth\":true"));
    assert!(saved.contains("\"roomsFirstTerrain\""));
    let restored = corpse_core::storage::deserialize(&saved).map_err(|e|e.to_string())?;
    assert_eq!(a.floors, restored.floors);
    let record=corpse_core::replay::ReplayRecord::from_run(&a);
    assert_eq!(record.rooms_first_birth, Field::Value(true));
    let replay=corpse_core::replay::ReplaySession::create(record,true).map_err(|e|e.to_string())?;
    let replayed=replay.engine.canonical_run().map_err(|e|e.to_string())?;
    assert_eq!(replayed.rooms_first_birth, Field::Value(true));
    assert_eq!(replayed.rooms_first_native_birth, Field::Missing);
    assert_eq!(replayed.floors.len(), a.floors.len());
    for (actual, expected) in replayed.floors.iter().zip(&a.floors) {
        assert_eq!(actual.tiles, expected.tiles);
        assert_eq!(actual.rooms_first_history, expected.rooms_first_history);
    }
    let mut altered=restored;
    let floor=std::sync::Arc::make_mut(&mut altered.floors[0]);
    floor.rooms_first_terrain.as_mut().unwrap()[0]="unknown-terrain".to_string();
    assert!(corpse_core::storage::validate(&altered).is_err());
    Ok(())
}

#[test]
#[ignore = "requires the bundled (or explicitly configured) rooms-first runtime"]
fn bundled_planner_materializes_floods_as_real_potion_loot() -> Result<(), String> {
    let run = corpse_core::startup::create_avatar_run_rooms_first("0-1-2:floods-loot-3")?;
    let floor=run.floor().expect("fresh floor");
    let loot=run.ground.get("1").expect("loot on floor one");
    let potion=loot.iter().find(|g|g.item.effect.as_ref().is_some_and(|effect|effect=="floods"))
        .expect("the chosen seed rolls the new potion");
    assert_eq!(potion.item.kind,"potion");
    assert_eq!(corpse_core::revision50_item_knowledge::display_name(&run,&potion.item),"Potion of Floods");
    let cell=potion.y as usize*floor.width()+potion.x as usize;
    assert!(!matches!(floor.tiles[cell].as_str(),"wall"|"water"|"chasm"|"lava"|"acid"));
    assert!(!loot.iter().any(|g|g.item.kind=="ring" && g.item.effect.as_ref().is_some_and(|effect|effect=="flight")));
    corpse_core::storage::validate(&run).map_err(|e|e.to_string())
}

#[test]
#[ignore = "requires the bundled (or explicitly configured) rooms-first runtime"]
fn generated_corpse_fungi_have_live_feasts_and_keep_old_replays_deterministic() -> Result<(),String> {
    use corpse_core::{fungus_feasts::is_fungus, replay::ReplayRecord, startup, storage};
    let run=startup::create_avatar_run_rooms_first("62")?;
    assert_eq!(run.rooms_first_fungus_feasts_birth,Field::Value(true));
    let saved=storage::serialize(&run).map_err(|e|e.to_string())?;
    let loaded=storage::deserialize(&saved).map_err(|e|e.to_string())?;
    let current=ReplayRecord::from_run(&loaded);
    let replay=corpse_core::replay::ReplaySession::create(current.clone(),true).map_err(|e|e.to_string())?;
    let replayed=replay.engine.canonical_run().map_err(|e|e.to_string())?;
    let mut old_record=current;
    old_record.rooms_first_fungus_feasts_birth=Field::Missing;
    let replay=corpse_core::replay::ReplaySession::create(old_record,true).map_err(|e|e.to_string())?;
    let old=replay.engine.canonical_run().map_err(|e|e.to_string())?;
    assert_eq!(replayed.rooms_first_fungus_feasts_birth,Field::Value(true));
    assert_eq!(old.rooms_first_fungus_feasts_birth,Field::Missing);
    assert_eq!(run.floor().unwrap().fungal_roots,replayed.floor().unwrap().fungal_roots);
    let mut total=0;
    for (floor, old_floor) in run.floors.iter().zip(&old.floors) {
        assert_eq!(floor.tiles,old_floor.tiles);
        let encounter_positions=|f:&Floor| f.encounters.as_ref().into_iter().flatten().map(|e|
            (e.kind.clone(),e.score,e.danger.clone(),e.sleeping,e.actor_ids.len())).collect::<Vec<_>>();
        assert_eq!(encounter_positions(floor),encounter_positions(old_floor));
        assert!(old_floor.fungal_roots.is_missing());
        let actors=run.actors_at(floor.depth);
        let old_actors=old.actors_at(floor.depth);
        let roots=floor.fungal_roots.as_ref().map(Vec::as_slice).unwrap_or(&[]);
        assert_eq!(actors.len(),old_actors.len()+roots.len());
        assert!(actors.iter().zip(old_actors).all(|(a,b)| {
            (a.x,a.y,&a.creature_kind,a.hp,a.max_hp,&a.state) ==
            (b.x,b.y,&b.creature_kind,b.hp,b.max_hp,&b.state)
        }));
        let loot=run.ground.get(&floor.depth.to_string()).map(|v|v.as_slice()).unwrap_or(&[]);
        let old_loot=old.ground.get(&floor.depth.to_string()).map(|v|v.as_slice()).unwrap_or(&[]);
        assert_eq!(loot.len(),old_loot.len());
        assert!(loot.iter().zip(old_loot).all(|(a,b)| {
            (a.x,a.y,&a.item.kind,&a.item.effect,&a.item.amulet_tier) ==
            (b.x,b.y,&b.item.kind,&b.item.effect,&b.item.amulet_tier)
        }));
        for source in actors.iter().filter(|a| !a.dead.value_or(false) && a.creature_kind.as_ref().is_some_and(|k| is_fungus(k))) {
            let links=roots.iter().filter(|r|r.fungus_id==source.id).collect::<Vec<_>>();
            assert_eq!(links.len(),2,"depth {} at {},{}",floor.depth,source.x,source.y);
            total+=1;
            for link in links {
                let corpse=actors.iter().find(|a|a.id==link.corpse_id).expect("linked corpse");
                assert_eq!(corpse.dead,Field::Value(true));
                assert_eq!(corpse.heartless,Field::Value(true));
                assert_eq!(corpse.hp,0.);
                assert_eq!(corpse.corpse_age,Field::Value(0.));
                assert!(loot.iter().all(|i|(i.x,i.y)!=(corpse.x,corpse.y)));
                assert!(actors.iter().all(|a|a.id==corpse.id || (a.x,a.y)!=(corpse.x,corpse.y)));
                assert_eq!(&link.grown_path(), &[(source.y as usize*floor.width()+source.x as usize) as f64]);
                assert_eq!(link.path.last(),Some(&((corpse.y as usize*floor.width()+corpse.x as usize) as f64)));
            }
        }
    }
    assert!(total>=3,"this seed must exercise several live fungus sources");
    Ok(())
}

#[test]
#[ignore = "slow complete run check; requires the rooms-first runtime"]
fn fungus_feasts_cover_full_room_first_runs() -> Result<(),String> {
    let mut totals=[0;3];
    for seed in ["4","59","62","90"] {
        let mut run=corpse_core::startup::create_avatar_run_rooms_first(seed)?;
        corpse_core::startup::ensure_floors(&mut run,40)?;
        corpse_core::storage::validate(&run).map_err(|e|e.to_string())?;
        for f in &run.floors {
            let actors=run.actors_at(f.depth);
            let links=f.fungal_roots.as_ref().map(Vec::as_slice).unwrap_or(&[]);
            for a in actors.iter().filter(|a| !a.dead.value_or(false) && a.creature_kind.as_ref()
                .is_some_and(|k|corpse_core::fungus_feasts::is_fungus(k))) {
                let count=links.iter().filter(|l| l.fungus_id==a.id).count();
                totals[count]+=1;
                if count==0 { eprintln!("No victim: seed {seed}, depth {}, at {},{}",f.depth,a.x,a.y); }
            }
        }
    }
    eprintln!("Rooms First fungus meal counts (0/1/2 victims): {totals:?}");
    assert_eq!(totals[0],0);
    assert!(totals[2]>=50);
    Ok(())
}

#[test]
fn native_backend_birth_rejects_invalid_flags_without_changing_legacy_saves() -> Result<(),Box<dyn std::error::Error>> {
    use corpse_core::{replay, startup, storage};
    let mut run=startup::create_avatar_run("0-1-2:4")?;
    assert_eq!(run.rooms_first_native_birth, Field::Missing);
    assert!(!storage::serialize(&run)?.contains("\"roomsFirstNativeBirth\""));
    let mut record=replay::ReplayRecord::from_run(&run);
    for invalid in [Field::Value(true),Field::Value(false),Field::Null] {
        run.rooms_first_native_birth=invalid.clone();
        let err=storage::validate(&run).unwrap_err();
        assert!(err.to_string().contains("Invalid native rooms-first birth policy"));
        record.rooms_first_native_birth=invalid;
        let err=replay::ReplaySession::create(record.clone(),true)
            .err().expect("invalid backend birth must not construct a replay");
        assert!(err.to_string().contains("Invalid native rooms-first birth policy"));
    }
    Ok(())
}

#[test]
fn native_backend_birth_survives_future_anchor_and_snapshot() -> Result<(),String> {
    use corpse_core::{future_floor, startup, temporal};
    let mut run=startup::create_avatar_run_rooms_first_native("0-1-2:4")?;
    let snapshot=temporal::Snapshot::capture(&run);
    assert_eq!(snapshot.state.rooms_first_native_birth,Field::Value(true));
    if !run.player.abilities.iter().any(|id|id==future_floor::ID) {
        run.player.abilities.push(future_floor::ID.into());
    }
    future_floor::capture_entry(&mut run)?;
    let anchor=run.future_floor.as_ref().and_then(|state|state.anchor.as_ref())
        .and_then(|anchor|anchor.native_state()).expect("native floor Future anchor");
    assert_eq!(anchor.rooms_first_native_birth,Field::Value(true));
    assert!(future_floor::restore(&mut run)?);
    assert_eq!(run.rooms_first_native_birth,Field::Value(true));
    startup::ensure_floors(&mut run,3)?;
    assert_eq!(run.floors.len(),3);
    Ok(())
}
