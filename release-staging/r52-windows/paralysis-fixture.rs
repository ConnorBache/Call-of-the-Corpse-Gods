// Create disposable test data in CI. This file is never in the player archive.
use corpse_core::{Command, Field, GasVent, engine, environment, portals, startup, terrain_runtime::RoomsVent};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let destination = std::env::args().nth(2).ok_or("missing fixture output")?;
    let mut r = startup::create_avatar_run_rooms_first_native("0-1-2:4")?;
    let f = r.floor().unwrap();
    let w = f.width();
    let x = r.player.x as usize;
    let y = r.player.y as usize;
    let i = y * w + x;
    assert!(x + 1 < w);
    r.player.conditions.clear();
    r.player.abilities.clear();
    r.player.active.clear();
    r.actors_at_mut(r.depth).clear();
    let f = r.floor_mut().unwrap();
    f.tiles[i] = "floor".into();
    f.tiles[i + 1] = "floor".into();
    f.fungal_roots = Field::Missing;
    f.environment = Field::Missing;
    f.vents=vec![GasVent {at:i as f64,gas:"paralysis".into(),countdown:1.,
        phase:"waiting".into(),..Default::default()}].into();
    let state=f.rooms_hazard_state.get_or_insert_with(Default::default);
    state.vents.clear();
    state.vent_clouds.clear();
    state.vents.insert(i,RoomsVent {radius:4,period:10,cyclic:true});
    let mut runtime=corpse_core::temporal::Engine::new(r)?;
    // An early-floor vent must first observe its full clear-air rest.
    // Wait for the real gas pulse before saving the Windows recovery scenario.
    for _ in 0..60 {
        if engine::condition(&runtime.run.player, "paralyzed") > 0. { break; }
        assert!(runtime.dispatch(&Command::Wait)?.took_turn);
    }
    assert!(engine::condition(&runtime.run.player,"paralyzed")>0.);
    assert_eq!(environment::gas_kind_at_tile(runtime.run.floor().unwrap(),i),Some("paralysis"));
    let saved=runtime.save()?;
    let mut r=corpse_core::temporal::Engine::load(&saved)?.run;
    std::fs::write(destination,saved)?;
    let initial = r.tick;
    for _ in 0..100 {
        let f = r.floor().unwrap();
        let at = portals::cell(f, r.player.x, r.player.y).unwrap();
        let gas = environment::gas_kind_at_tile(f, at);
        if gas != Some("paralysis") && engine::condition(&r.player, "paralyzed") <= 0. {
            let clear = r.tick;
            assert!(clear >= initial + 2. && r.status == "playing");
            let old = (r.player.x, r.player.y);
            assert!(engine::dispatch(&mut r, &Command::Move {dx: 1., dy: 0.})?.took_turn);
            assert!((r.player.x, r.player.y) != old);
            println!(r#"{{"initial":{initial},"clear":{clear}}}"#);
            return Ok(());
        }
        assert!(engine::dispatch(&mut r, &Command::Wait)?.took_turn);
    }
    Err("The fixture did not recover within one hundred turns".into())
}
