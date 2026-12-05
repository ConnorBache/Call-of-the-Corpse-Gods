//! Acceptance smoke for a real new-run rooms-first game, not a map render.
//! The descent smoke deliberately relocates to the downstairs tile after one
//! regular turn; it is not a playthrough or a balancing result.
use corpse_core::{Command, Run, engine, startup, storage};
use std::{env, fs};

fn snapshot(r: &Run) -> serde_json::Value {
    let f = r.floor().expect("active floor");
    let terrain = f.rooms_first_terrain.as_ref().expect("rooms-first terrain");
    let mats = f.rooms_first_materials.as_ref().expect("rooms-first materials");
    assert_eq!(terrain.len(), f.tiles.len());
    assert_eq!(mats.len(), f.tiles.len());
    assert!(r.rooms_first_birth.value_or(false));
    assert!(f.rooms_first_history.as_ref().is_some());
    assert!(f.rooms_first_up_approach.value_or(usize::MAX) < f.tiles.len());
    assert!(!r.actors_at(r.depth).is_empty());
    serde_json::json!({
        "depth": r.depth, "tiles": f.tiles.len(),
        "actors": r.actors_at(r.depth).len(), "tick": r.tick,
        "x": r.player.x, "y": r.player.y,
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let seed = args.next().unwrap_or_else(|| "rooms-first-release-check".into());
    let extra: Vec<_> = args.collect();
    let save_path = extra.iter().find(|arg| arg.as_str() != "--full-depth");
    let mut run = startup::create_avatar_run_rooms_first(&seed)?;
    let first = snapshot(&run);
    let repeated = startup::create_avatar_run_rooms_first(&seed)?;
    assert!(storage::canonical_equal(&storage::canonical_value(&run)?, &storage::canonical_value(&repeated)?));
    assert!(engine::dispatch(&mut run, &Command::Wait)?.took_turn);
    let raw = storage::serialize(&run)?;
    let mut restored = storage::deserialize(&raw)?;
    assert_eq!(snapshot(&run), snapshot(&restored));

    let floor = restored.floor().unwrap();
    let down = floor.tiles.iter().position(|t| t == "down").expect("floor one has stairs");
    let width = floor.width();
    restored.player.x = (down % width) as f64;
    restored.player.y = (down / width) as f64;
    let previous = restored.depth;
    engine::dispatch(&mut restored, &Command::Descend)?;
    assert!(restored.depth > previous);
    let second = snapshot(&restored);
    if let Some(out) = save_path {
        fs::write(out, storage::serialize(&restored)?)?;
    }
    if extra.iter().any(|arg| arg == "--full-depth") {
        startup::ensure_floors(&mut restored, 40)?;
        assert_eq!(restored.floors.len(), 40);
        for (idx, f) in restored.floors.iter().enumerate() {
            assert_eq!(f.depth, (idx+1) as f64);
            assert_eq!(f.rooms_first_terrain.as_ref().unwrap().len(), f.tiles.len());
        }
        let floor20=restored.actors_at(20.);
        assert!(floor20.iter().any(corpse_core::finale::is_boss));
        let floor40=restored.actors_at(40.);
        assert_eq!(floor40.iter().filter(|a| a.creature_kind.as_ref().is_some_and(|k|k=="dragon")).count(),5);
        assert!(matches!(restored.floors[29].apollyon_landmark.as_ref(),
            Some(corpse_core::apollyon_features::Landmark::Pearl{..})));
        assert!(matches!(restored.floors[39].apollyon_landmark.as_ref(),
            Some(corpse_core::apollyon_features::Landmark::Portal{..})));
        assert!(!restored.floors.last().unwrap().tiles.iter().any(|t| t=="down"));
        storage::validate(&restored)?;
    }
    let legacy = startup::create_avatar_run(&seed)?;
    assert!(!legacy.rooms_first_birth.value_or(false));
    assert!(legacy.floor().unwrap().rooms_first_materials.is_missing());
    println!("{}", serde_json::json!({"seed": seed, "first": first, "transition": second,
        "generatedFloors": restored.floors.len(), "legacyPreserved": true}));
    Ok(())
}
