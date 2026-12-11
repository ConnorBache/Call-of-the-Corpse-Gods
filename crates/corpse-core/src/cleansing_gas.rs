//! Lever-operated room emitters. Only the outlet receives gas directly; the
//! native gas kernel handles spread, dissipation, mixing and ignition.
use crate::{cleansing_rooms::Kind, environment, Floor, Run};

fn pressure(kind: Kind, area: usize) -> Option<(&'static str, f64)> {
    // A corner outlet feeds a whole room first. Dark needs enough pressure to
    // carry the dissipating front past a normal open hall; Fire needs to carry
    // only to the room's deliberately separate flame. Bounds prevent an
    // oversized or sealed room from accumulating a high-volume gas bomb.
    let area = area.clamp(12, 144) as f64;
    match kind {
        Kind::Dark => Some((environment::EVERDARK, 5. * area - 16.)),
        Kind::Fire => Some(("flammable", 3. * area + 16.)),
        Kind::Acid => None,
    }
}

fn feed(f: &mut Floor, at: usize, gas: &str, target: f64) -> Result<(), String> {
    if at >= f.tiles.len() || !environment::gas_passable(f, at) { return Ok(()); }
    if !matches!(f.tiles[at].as_str(), "floor" | "grass" | "shallow-water" | "water") {
        return Ok(()); // The fixture is buried or has collapsed.
    }
    if environment::gas_kind_at_tile(f, at).is_some_and(|other| other != gas) {
        return Ok(()); // Let the ordinary mixing rules resolve foreign clouds.
    }
    let existing = f.environment.as_ref().and_then(|e| e.gas_volume.as_ref())
        .and_then(|v| v.get(at)).copied().unwrap_or(0.);
    if target > existing {
        environment::add_gas(f, at, gas, target - existing, -1.)?;
    }
    Ok(())
}

/// Called immediately before the waking floor's usual fire/gas passes. Only
/// active emitters are supplied; shutting one off does not erase old gas.
/// S outlet checks; each actual deposit delegates to add_gas (O(V) worst
/// case in map cells, including environment initialization).
pub(crate) fn tick(r: &mut Run, sources: &[(usize, Kind, usize)]) -> Result<(), String> {
    if sources.is_empty() || crate::dreamwalking::context_dream(r) { return Ok(()); }
    let f = r.floor_mut().ok_or("Missing cleansing-room floor")?;
    for &(at, kind, area) in sources {
        if let Some((gas, target)) = pressure(kind, area) { feed(f, at, gas, target)?; }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleansing_gas_dark_spills_through_open_hall_then_goes_dark_only_while_fed() {
        let mut r: Run = serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        let w = r.floor().unwrap().width();
        assert!(w >= 20 && r.floor().unwrap().height() >= 10);
        let at = |x, y| y * w + x;
        let source = at(2, 2);
        let second_room_entry = at(12, 5);
        let distant_corner = at(18, 8);
        {
            let f = r.floor_mut().unwrap();
            f.tiles.fill("wall".into());
            f.doors = crate::Field::Missing;
            f.environment = crate::Field::Missing;
            for y in 2..9 {
                for x in (2..9).chain(12..19) { f.tiles[at(x, y)] = "floor".into(); }
            }
            for x in 9..12 { f.tiles[at(x, 5)] = "floor".into(); }
        }
        let mut rng = 371257;
        let mut near = 0;
        let mut far = 0;
        for t in 0..320 {
            tick(&mut r, &[(source, Kind::Dark, 49)]).unwrap();
            let f = r.floor_mut().unwrap();
            environment::propagate_gas(f, &mut rng, &[]).unwrap();
            if t >= 270 {
                assert!(environment::everdark_at(f, source));
                near += usize::from(environment::everdark_at(f, second_room_entry));
                far += usize::from(environment::everdark_at(f, distant_corner));
            }
        }
        assert!(near > 35 && far < 10, "near={near}, far={far}");
        tick(&mut r, &[]).unwrap();
        assert!(environment::everdark_at(r.floor().unwrap(), source), "switch-off is not an instant purge");
        let f = r.floor_mut().unwrap();
        for _ in 0..800 {
            if !(0..f.tiles.len()).any(|i|environment::everdark_at(f,i)) { return; }
            environment::propagate_gas(f, &mut rng, &[]).unwrap();
        }
        panic!("Everdark did not disperse after switch-off");
    }

    #[test]
    fn cleansing_gas_fire_starts_only_at_its_source_and_uses_native_ignition() {
        let mut r: Run = serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision = 52.0.into();
        let w = r.floor().unwrap().width();
        let source = 8 * w + 8;
        let f = r.floor_mut().unwrap();
        f.tiles.fill("floor".into());
        f.environment = crate::Field::Missing;
        f.doors = crate::Field::Missing;
        tick(&mut r, &[]).unwrap();
        assert!(environment::gas_kind_at_tile(r.floor().unwrap(), source).is_none());
        tick(&mut r, &[(source, Kind::Fire, 36)]).unwrap();
        let f = r.floor_mut().unwrap();
        assert_eq!(environment::gas_kind_at_tile(f, source), Some("flammable"));
        assert!(environment::gas_kind_at_tile(f, source + 1).is_none());
        let mut rng = 371257;
        environment::propagate_gas(f, &mut rng, &[]).unwrap();
        assert_eq!(environment::gas_kind_at_tile(f, source + 1), Some("flammable"));
        // Keep a real brazier separate from the vent, as native room generation
        // does. Gas type remains as a zero-volume residue after ignition.
        let ignition=source+3;
        f.permanent_fire=vec![ignition as f64].into();
        for _ in 0..60 {
            tick(&mut r, &[(source, Kind::Fire, 36)]).unwrap();
            environment::propagate_gas(r.floor_mut().unwrap(), &mut rng, &[]).unwrap();
            let mut fire=crate::fire_adapter::FireAdapter::new(&mut r,vec![]).unwrap();
            assert!(fire.advance().unwrap().is_empty(),"ordinary flammable gas does not explode");
            drop(fire);
            let e=r.floor().unwrap().environment.as_ref().unwrap();
            let fire=e.fire_kind.as_ref().unwrap();
            if fire.iter().enumerate().any(|(i,k)|k.as_deref()==Some("gas")
                    && e.gas_volume.as_ref().unwrap()[i]==0.) {
                assert_eq!(fire[ignition].as_deref(),Some("brazier"));
                return;
            }
        }
        panic!("Flammable gas did not reach and ignite from the brazier");
    }
}
