//! Authored Mercuria lever and one-sap-per-run Veridian interaction.
use crate::{Floor, GroundItem, Item, Run};
pub fn activate_mercuria(f: &mut Floor) -> bool { activate_mercuria_revision(f,29.) }
pub fn activate_mercuria_revision(f: &mut Floor, revision: f64) -> bool {
    let w = f.width();
    let n = f.tiles.len();
    let Some(e) = f.godbeast_event.as_mut() else {
        return false;
    };
    if e.kind != "Mercuria" || e.activated.value_or(false)
        || (revision >= 51. && crate::revision51_stairs::tile(&f.tiles[e.y as usize*w+e.x as usize])) {
        return false;
    }
    e.activated = true.into();
    e.flood_age = 0.0.into();
    f.dirty = true;
    f.ichor.get_or_insert_with(|| vec![0.; n])[e.y as usize * w + e.x as usize] = 100.;
    true
}
pub fn lever_pending(r: &Run, x: f64, y: f64) -> bool {
    r.floor()
        .and_then(|f| f.godbeast_event.as_ref())
        .is_some_and(|e| {
            e.kind == "Mercuria"
                && !e.activated.value_or(false)
                && e.lever.as_ref().is_some_and(|p| p.x == x && p.y == y)
        })
}
pub(crate) fn wall_lever_at(f:&Floor, at:usize)->bool {
    f.tiles.get(at).is_some_and(|tile|tile=="wall")
        && f.godbeast_event.as_ref().is_some_and(|e| e.kind=="Mercuria"
            && e.lever.as_ref().is_some_and(|p|p.x==(at%f.width()) as f64 && p.y==(at/f.width()) as f64))
}

/// No simulation RNG. Reward uses the authored seed/depth population stream.
pub fn pull_lever(r: &mut Run, x: f64, y: f64) -> Result<bool, String> {
    if !lever_pending(r, x, y) {
        return Ok(false);
    }
    let revision = r.simulation_revision.value_or(29.);
    if !activate_mercuria_revision(r.floor_mut().unwrap(),revision) {
        return Ok(false);
    }
    let e = r.floor().unwrap().godbeast_event.as_ref().unwrap().clone();
    if !e.reward_created.value_or(false) {
        let mut rng =
            crate::population::population_random(&format!("{}:floor:{}:Mercuria", r.seed, r.depth));
        let depth = r.depth as u32;
        let item = crate::equipment::make_mercuria_reward(r, depth, &mut rng)?;
        r.next_id += 1.;
        let placement=crate::item_placement::place_ground_item(
            r,
            r.depth,
            GroundItem {
                x: e.x,
                y: e.y,
                item,
                ..Default::default()
            },
            |r, d| crate::startup::ensure_floors(r, d as u32),
        )?;
        if let crate::item_placement::PlacementResult::Placed{depth,x,y}=placement {
            if depth==r.depth {crate::events::at(r,"E78","diamond-gold",crate::events::Stage::Special,&[crate::events::EventPoint{x,y}]);}
        }
        r.floor_mut()
            .unwrap()
            .godbeast_event
            .as_mut()
            .unwrap()
            .reward_created = true.into();
    }
    crate::engine::log(
        r,
        if crate::mercuria_rules::current(r) {
            "You pull Mercuria’s lever. Ichor rises from the well around a gleaming tier 9 amulet."
        } else {
            "You pull Mercuria’s lever. Ichor rises from the well around a gleaming permanent."
        },
        "player",
    );
    crate::events::actor_event(
        r,
        &r.player,
        "pulse",
        "Mercuria’s well",
        Some(crate::events::EventPoint { x: e.x, y: e.y }),
        None,
    );
    Ok(true)
}
#[derive(Debug)]
pub struct TapResult {
    pub success: bool,
    pub message: &'static str,
    pub sap: Option<Item>,
}
pub fn tap_veridian(r: &mut Run) -> TapResult {
    let valid = r
        .floors
        .iter()
        .find(|f| f.depth == r.depth)
        .and_then(|f| f.godbeast_event.as_ref())
        .is_some_and(|e| {
            e.kind == "Veridian" && (r.player.x - e.x).abs().max((r.player.y - e.y).abs()) == 1.
        });
    if !valid {
        return TapResult {
            success: false,
            message: if r.simulation_revision.value_or(29.)>=33. {"You must stand next to Verdania to use the tree tap."} else {"You must stand next to Veridian to use the tree tap."},
            sap: None,
        };
    }
    if r.veridian_sap_harvested.value_or(false)
        || r.floors.iter().any(|f| {
            f.godbeast_event
                .as_ref()
                .is_some_and(|e| e.tapped.value_or(false))
        })
    {
        return TapResult {
            success: false,
            message: if r.simulation_revision.value_or(29.)>=33. {"Verdania has already yielded its one gift this run."} else {"Veridian has already yielded its one gift this run."},
            sap: None,
        };
    }
    if crate::revision50::enabled(r) && crate::revision50_inventory::space_for(r,
        &Item { kind: "potion".into(), ..Default::default() }) < 1.0 {
        return TapResult { success: false,
            message: "Make room in your potion section before collecting Verdania Sap.", sap: None };
    }
    r.floor_mut()
        .unwrap()
        .godbeast_event
        .as_mut()
        .unwrap()
        .tapped = true.into();
    r.veridian_sap_harvested = true.into();
    let item = Item {
        id: r.next_id,
        name: if r.simulation_revision.value_or(29.)>=33. {"Verdania Sap"} else {"Veridian Sap"}.into(),
        glyph: "!".into(),
        kind: "potion".into(),
        effect: "Veridian Sap".to_string().into(),
        identified: true.into(),
        ..Default::default()
    };
    r.next_id += 1.;
    crate::animation_enemy::mark(r, &r.player, "E82", "droplet-leaf", crate::events::Stage::Special);
    TapResult {
        success: true,
        message: if r.simulation_revision.value_or(29.)>=33. {"The tree tap breaks as you collect Verdania Sap."} else {"The tree tap breaks as you collect Veridian Sap."},
        sap: Some(item),
    }
}

#[cfg(test)]
#[test]
fn native_mercuria_wall_lever_bump_opens_well_once_without_moving() {
    use crate::{Command, engine::dispatch};
    for i in 0..24 {
        let seed=format!("wall-mercuria-{i}");
        let Ok(mut r)=crate::startup::create_avatar_run_rooms_first_native(&seed) else{continue;};
        let Some(depth)=(5..=15).find(|&d|crate::rooms_population::godbeast_kind(&r,d).as_deref()==Some("Mercuria")) else{continue;};
        // This is the same native layout/population installation used by travel.
        crate::startup::ensure_floors(&mut r,depth).expect("Mercuria floor generation");
        assert!(crate::travel::travel_to(&mut r,depth as f64,false,false).unwrap());
        let f=r.floor().unwrap();
        let e=f.godbeast_event.as_ref().unwrap();
        let lever=e.lever.as_ref().unwrap();
        let (x,y)=(lever.x,lever.y);
        let w=f.width();
        let at=y as usize*w+x as usize;
        assert!(wall_lever_at(f,at));
        assert!(x>=e.room.left && x<=e.room.right && y>=e.room.top && y<=e.room.bottom);
        let visible=crate::hazard_memory::observed_hazards_at_revision(f,at,r.tick,52.);
        let feature=visible.feature.as_ref().unwrap();
        assert_eq!((&*feature.glyph,&*feature.name),("/","Mercuria’s lever"));
        let access=crate::generation::reachable_without_braziers(f,None);
        let approach=crate::generation::cardinal_neighbors(at,w,f.height()).into_iter().find(|&p|
            access.contains(&p) && matches!(f.tiles[p].as_str(),"floor"|"grass"|"shallow-water")
                && !r.actors_at(r.depth).iter().any(|a|a.x==(p%w) as f64 && a.y==(p/w) as f64)
                && !f.rooms_first_trap_doors.as_ref().is_some_and(|m|m.values().any(|cells|cells.contains(&p))))
            .expect("Wall mount should have a reachable cardinal approach");
        let (px,py)=((approach%w) as f64,(approach/w) as f64);
        r.player.x=px;
        r.player.y=py;
        let mut r=crate::storage::deserialize(&crate::storage::serialize(&r).unwrap()).unwrap();
        let expected_id=r.next_id;
        let bump=Command::Move {dx:x-px,dy:y-py};
        assert!(dispatch(&mut r,&bump).unwrap().took_turn);
        assert_eq!((r.player.x,r.player.y),(px,py));
        let f=r.floor().unwrap();
        assert!(wall_lever_at(f,at));
        let e=f.godbeast_event.as_ref().unwrap();
        assert!(e.activated.value_or(false) && e.reward_created.value_or(false));
        assert_eq!(r.ground[&depth.to_string()].iter().filter(|g|g.item.id==expected_id && g.item.kind=="amulet").count(),1);
        assert!(!dispatch(&mut r,&bump).unwrap().took_turn);
        assert!(r.log.iter().any(|line|line.starts_with("You pull Mercuria’s lever.")));
        return;
    }
    panic!("No early Mercuria floor in native test seeds");
}
