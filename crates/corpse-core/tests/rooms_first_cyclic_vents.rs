//! Rooms First's fixed-duty vents share the genuine generated game pathway.
use corpse_core::{Field, environment, replay::{ReplayRecord,ReplaySession}, startup, storage};

#[test]
#[ignore = "requires the bundled (or explicitly configured) rooms-first runtime"]
fn generated_vents_keep_their_clock_after_reload_and_exclude_flammable() -> Result<(),String> {
    for seed in ["0-1-2:1","0-1-2:3"] {
        let mut run=startup::create_avatar_run_rooms_first(seed)?;
        assert_eq!(run.rooms_first_cyclic_vents_birth,Field::Value(true));
        let record=ReplayRecord::from_run(&run);
        let mut old_record=record.clone();
        old_record.rooms_first_cyclic_vents_birth=Field::Missing;
        old_record.vent_dispersion_from=Field::Missing;
        let session=ReplaySession::create(old_record,true).map_err(|e|e.to_string())?;
        let old=session.engine.canonical_run().map_err(|e|e.to_string())?;
        let current=ReplaySession::create(record,true).map_err(|e|e.to_string())?;
        let replay=current.engine.canonical_run().map_err(|e|e.to_string())?;
        assert_eq!(run.floors,replay.floors);
        let old_floor=old.floor().unwrap();
        // This section exercises the archived fixed-footprint clock.
        run.vent_dispersion_from=Field::Missing;
        let f=run.floor_mut().unwrap();
        assert_eq!(f.tiles,old_floor.tiles);
        let legacy=old_floor.vents.as_ref().unwrap();
        let now=f.vents.as_ref().unwrap();
        assert!(!now.is_empty());
        assert_eq!(legacy.len(),now.len());
        for (v,old) in now.iter().zip(legacy) {
            assert!(matches!(v.gas.as_str(),"caustic"|"paralysis"));
            assert_eq!((v.at,v.countdown),(old.at,old.countdown));
        }
        let at=legacy.iter().find(|v|v.gas=="flammable").expect("reference seed with legacy flammable vent").at as usize;
        let duration=f.rooms_hazard_state.as_ref().unwrap().vents[&at].cloud_turns();
        let before=now.iter().find(|v|v.at==at as f64).unwrap().countdown as u32;
        for _ in 0..before { environment::tick_vents(f)?; }
        assert!(environment::gas_kind_at_tile(f,at).is_some());
        let saved=storage::serialize(&run).map_err(|e|e.to_string())?;
        let mut loaded=storage::deserialize(&saved).map_err(|e|e.to_string())?;
        let f=loaded.floor_mut().unwrap();
        assert!(f.rooms_hazard_state.as_ref().unwrap().vent_clouds.contains_key(&at));
        for _ in 0..duration-1 {
            environment::tick_vents(f)?;
            assert!(f.rooms_hazard_state.as_ref().unwrap().vent_clouds.contains_key(&at));
        }
        environment::tick_vents(f)?;
        assert!(!f.rooms_hazard_state.as_ref().unwrap().vent_clouds.contains_key(&at));
    }
    Ok(())
}
