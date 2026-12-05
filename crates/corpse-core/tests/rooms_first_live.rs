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
