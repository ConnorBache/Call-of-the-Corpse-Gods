//! End-to-end native generation: no Python path or bundled sidecar is required.
use corpse_core::{Command, Field, engine, replay, startup, storage};

#[test]
fn native_birth_keeps_its_backend_on_save_and_replay() -> Result<(), Box<dyn std::error::Error>> {
    let mut run = startup::create_avatar_run_rooms_first_native("0-1-2:4")?;
    assert_eq!(run.rooms_first_birth, Field::Value(true));
    assert_eq!(run.rooms_first_native_birth, Field::Value(true));
    assert_eq!(run.collapse_landing_and_teeth_from, Field::Value(0));
    let repeat = startup::create_avatar_run_rooms_first_native("0-1-2:4")?;
    assert_eq!(storage::canonical_value(&run)?, storage::canonical_value(&repeat)?);

    assert!(engine::dispatch(&mut run, &Command::Wait)?.took_turn);
    let save = storage::serialize(&run)?;
    assert!(save.contains("\"roomsFirstNativeBirth\":true"));
    let restored = storage::deserialize(&save)?;
    assert_eq!(restored.rooms_first_native_birth, Field::Value(true));
    assert_eq!(restored.floors, run.floors);
    assert_eq!(storage::canonical_value(&run)?, storage::canonical_value(&restored)?);

    let record = replay::ReplayRecord::from_run(&run);
    assert_eq!(record.rooms_first_native_birth, Field::Value(true));
    let session = replay::ReplaySession::create(record, true)?;
    let start = session.engine.canonical_run()?;
    assert_eq!(start.rooms_first_native_birth, Field::Value(true));
    assert_eq!(start.collapse_landing_and_teeth_from, Field::Value(0));
    for (actual, expected) in start.floors.iter().zip(&repeat.floors) {
        assert_eq!(actual.tiles, expected.tiles);
        assert_eq!(actual.rooms_first_history, expected.rooms_first_history);
    }
    Ok(())
}

#[test]
fn native_rooms_first_descends_and_installs_all_three_landmarks() -> Result<(), Box<dyn std::error::Error>> {
    let mut run = startup::create_avatar_run_rooms_first_native("62")?;
    assert_eq!(run.floors.len(), 2);
    let f = run.floor().unwrap();
    let at = f.tiles.iter().position(|t| t == "down").unwrap();
    let width = f.width();
    // This isolates the real native descent dispatch, not a gameplay playthrough.
    run.player.x = (at % width) as f64;
    run.player.y = (at / width) as f64;
    assert!(engine::dispatch(&mut run, &Command::Descend)?.took_turn);
    assert_eq!(run.depth, 2.);
    assert_eq!(run.floors.len(), 3);
    startup::ensure_floors(&mut run, 40)?;
    assert_eq!(run.floors.len(), 40);
    storage::validate(&run)?;
    let f20 = run.actors_at(20.);
    assert!(f20.iter().any(corpse_core::finale::is_boss));
    assert!(matches!(run.floors[29].apollyon_landmark.as_ref(),
        Some(corpse_core::apollyon_features::Landmark::Pearl{..})));
    assert!(matches!(run.floors[39].apollyon_landmark.as_ref(),
        Some(corpse_core::apollyon_features::Landmark::Portal{..})));
    assert_eq!(run.actors_at(40.).iter().filter(|a|
        a.creature_kind.as_ref().is_some_and(|k|k == "dragon")).count(), 5);
    assert!(!run.floors[39].tiles.iter().any(|t|t=="down"));
    Ok(())
}
