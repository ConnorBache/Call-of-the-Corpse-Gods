//! Native Rooms First generation for the versioned Rust birth policy.
//! Historical seeds retain their original Python horde placement backend.
mod biomes;
mod features;
mod geometry;
mod hordes;
mod lakes;
mod loot;
mod objectives;
mod rng;
mod stairs;
mod wire;
mod waterfalls;

use super::History;
use geometry::{N, pos};
use serde_json::{Value, json};
use stairs::{Ground, point};

/// Generate a single native-policy floor. As before, try at most 16
/// population layouts, each with up to 20 deterministic scaffold retries.
#[cfg(test)]
pub(super) fn generate(seed:&str,depth:u32,history:Option<&History>,extras:&[Value], teeth_disks:bool)->Result<Value,String>{
    generate_with_everdark(seed,depth,history,extras,teeth_disks,false)
}

#[cfg(test)]
pub(super) fn generate_with_everdark(seed:&str,depth:u32,history:Option<&History>,extras:&[Value],teeth_disks:bool,everdark:bool)->Result<Value,String>{
    generate_with_terrain_options(seed,depth,history,extras,teeth_disks,everdark,false,false)
}
pub(super) fn generate_with_terrain_options(seed:&str,depth:u32,history:Option<&History>,extras:&[Value],teeth_disks:bool,everdark:bool,waterfall_slots:bool,plant_groves:bool)->Result<Value,String>{
    generate_with_population_check(seed,depth,history,extras,teeth_disks,everdark,waterfall_slots,plant_groves,|_|Ok(true))
}
pub(super) fn generate_with_population_check(seed:&str,depth:u32,history:Option<&History>,extras:&[Value],
    teeth_disks:bool,everdark:bool,waterfall_slots:bool,plant_groves:bool,accept:impl FnMut(&Value)->Result<bool,String>)->Result<Value,String>{
    generate_with_population_check_and_blizzard(seed,depth,history,extras,teeth_disks,everdark,waterfall_slots,plant_groves,false,accept)
}
pub(super) fn generate_with_blizzard(seed:&str,depth:u32,history:Option<&History>,extras:&[Value],teeth_disks:bool,everdark:bool,waterfall_slots:bool,plant_groves:bool,blizzards:bool)->Result<Value,String>{
    generate_with_population_check_and_blizzard(seed,depth,history,extras,teeth_disks,everdark,waterfall_slots,plant_groves,blizzards,|_|Ok(true))
}
pub(super) fn generate_with_population_check_and_blizzard(seed:&str,depth:u32,history:Option<&History>,extras:&[Value],
    teeth_disks:bool,everdark:bool,waterfall_slots:bool,plant_groves:bool,blizzards:bool,accept:impl FnMut(&Value)->Result<bool,String>)->Result<Value,String>{
    generate_with_population_check_and_shifting(seed,depth,history,extras,teeth_disks,everdark,waterfall_slots,plant_groves,blizzards,false,accept)
}
pub(super) fn generate_with_population_check_and_shifting(seed:&str,depth:u32,history:Option<&History>,extras:&[Value],
    teeth_disks:bool,everdark:bool,waterfall_slots:bool,plant_groves:bool,blizzards:bool,shifting_pits:bool,accept:impl FnMut(&Value)->Result<bool,String>)->Result<Value,String>{
    generate_with_population_check_and_puddles(seed,depth,history,extras,teeth_disks,everdark,waterfall_slots,plant_groves,blizzards,shifting_pits,false,accept)
}
pub(super) fn generate_with_population_check_and_puddles(seed:&str,depth:u32,history:Option<&History>,extras:&[Value],
    teeth_disks:bool,everdark:bool,waterfall_slots:bool,plant_groves:bool,blizzards:bool,shifting_pits:bool,puddles:bool,mut accept:impl FnMut(&Value)->Result<bool,String>)->Result<Value,String>{
    let anchor=history.and_then(|h|h.next_up_anchor).map(|[x,y]|(x as i16,y as i16));
    let first=history.and_then(|h|h.sphinx_first_depth);
    let mut failures=Vec::new();
    for attempt in 0..16 {
        let terrain_seed=if attempt==0{seed.into()}else{format!("{seed}:horde-layout-retry:{attempt}")};
        let Some(pre)=wire::prepare_with_puddles(seed,&terrain_seed,depth,anchor,first,extras,teeth_disks,everdark,waterfall_slots,plant_groves,blizzards,shifting_pits,puddles)else{
            failures.push("no compatible layout, objective or loot placement".to_owned());
            continue;
        };
        let s=&pre.stairs;
        let f=&s.terrain().floor;
        let geometry_seed=f.seed.to_string();
        let tiles:[&str;N]=std::array::from_fn(|i|s.tile_at(point(i)));
        let rooms:Vec<_>=f.rooms.iter().map(|r|hordes::Room{biome:biomes::biome_id(f.biomes[r.part]).into(),
            center:pos(r.center),cells:r.tiles.iter().copied().map(pos).collect()}).collect();
        let doors:Vec<_>=s.doors.iter().copied().map(pos).collect();
        let reserved:Vec<_>=pre.occupied.iter().copied().chain(s.reserved.iter().copied())
            .chain(s.terrain().actors.keys().copied()).chain(s.fixtures.iter().map(|t|t.at))
            .chain([Some(s.up.approach),s.down.as_ref().map(|d|d.approach)].into_iter().flatten())
            .map(pos).collect();
        let loot:Vec<_>=pre.draws.iter().map(|d|d.index).collect();
        let plan=match hordes::populate(&hordes::Input{
            seed:&geometry_seed,depth,tiles:&tiles,rooms:&rooms,doors:&doors,reserved:&reserved,
            up:pos(s.up.middle),loot:&loot,
        }){
            Ok(p)=>p,
            Err(e)=>{failures.push(e);continue;}
        };
        let scripted=depth==40;
        let mut mobs=vec![];
        for (i,group) in plan.groups.iter().enumerate(){
            for body in &group.bodies{
                mobs.push(wire::express_horde_mob(&body.species,body.at,(!scripted).then_some(&group.pack_id),
                    (!scripted).then_some(i+1),scripted,hordes::species_blessings(&body.species)));
            }
        }
        let horde=json!({"points":plan.points,"blessings":plan.blessings,"count":plan.count,
            "tier_match":plan.tier_match,"lair_match":plan.lair_match});
        let payload=wire::express(&pre,attempt,extras,mobs,horde,hordes::species_blessings)
            .ok_or_else(||format!("Invalid loot or objective for native floor {depth}"))?;
        if accept(&payload)? {
            if std::env::var_os("CORPSE_TERRAIN_CENSUS").is_some() { wire::survey(seed,&pre,&payload); }
            return Ok(payload);
        }
        failures.push("No safe rooms-first cell for Borge".to_owned());
    }
    failures.sort_unstable();
    failures.dedup();
    Err(format!("Could not populate native rooms-first floor {depth}: {}",failures.join("; ")))
}

#[test]
fn native_layouts_cover_full_depths_and_keep_scripted_endgame(){
    use std::{collections::BTreeSet,time::Instant};
    let mut samples=vec![];
    let mut retries=0;
    let mut observed_teeth_disks=0;
    let mut observed_lake_clipped_teeth=false;
    let begin=Instant::now();
    for seed in ["4","59","62","90"]{
        let mut history=None;
        for depth in 1..=40{
            let now=Instant::now();
            let floor=generate(seed,depth,history.as_ref(),&[],true).unwrap_or_else(|e|panic!("seed {seed} depth {depth}: {e}"));
            samples.push(now.elapsed().as_secs_f64()*1000.);
            retries+=floor["geometry_retry"].as_u64().unwrap();
            let h=&floor["history"];
            let anchor=h["next_up_anchor"].as_array().map(|a|[a[0].as_u64().unwrap()as usize,a[1].as_u64().unwrap()as usize]);
            history=Some(History{next_up_anchor:anchor,sphinx_first_depth:h["sphinx_first_depth"].as_u64().map(|v|v as u32)});
            assert_eq!(floor["tiles"].as_array().unwrap().len(),N);
            assert_eq!(floor["depth"],depth);
            assert_eq!(floor["down"].is_null(),depth==40);
            let teeth:BTreeSet<_>=floor["tiles"].as_array().unwrap().iter().enumerate()
                .filter_map(|(i,t)|(t=="teeth").then(||point(i))).collect();
            let mut explained=BTreeSet::new();
            for &(x,y) in &teeth {
                let disk:BTreeSet<_>=(-2..=2).flat_map(|dx|(-2..=2)
                    .filter(move |&dy|dx*dx+dy*dy<=4).map(move |dy|(x+dx,y+dy))).collect();
                if disk.is_subset(&teeth) { explained.extend(disk); observed_teeth_disks+=1; }
            }
            if seed=="4" && depth==24 {
                observed_lake_clipped_teeth=teeth.len()>explained.len();
            }
            let mobs=floor["mobs"].as_array().unwrap();
            let loot=floor["loot"].as_array().unwrap();
            let mut occupied=BTreeSet::new();
            for obj in mobs.iter().chain(loot){
                let a=obj["at"].as_array().unwrap();
                let p=(a[0].as_u64().unwrap()as i16,a[1].as_u64().unwrap()as i16);
                assert!(occupied.insert(p),"double claim at {p:?} seed {seed} depth {depth}");
            }
            let goal=&floor["objective"]["kind"];
            match depth{
                20=>assert_eq!(goal,"flesh-administrator"),
                30=>{assert_eq!(goal,"pearl-of-the-flesh");assert!(floor["objective"]["effigy"].is_array());}
                40=>{
                    assert_eq!(goal,"portal-to-apollyon");
                    assert_eq!(mobs.iter().filter(|m|m["species"]=="dragon"&&m["scripted"]==true).count(),5);
                }
                _=>assert!(goal.is_null())
            }
        }
    }
    assert!(observed_teeth_disks>0,"no intact Ground Teeth disks generated in test seeds");
    assert!(observed_lake_clipped_teeth,"seed 4 floor 24 should retain a clipped teeth patch");
    samples.sort_by(f64::total_cmp);
    eprintln!("Native full plan: {} floors, {} geometry retries, median {:.2}ms, p95 {:.2}ms, max {:.2}ms; suite {:.2}s",
        samples.len(),retries,samples[samples.len()/2],samples[samples.len()*95/100],samples.last().unwrap(),begin.elapsed().as_secs_f64());
}

#[test]
fn waterfall_borge_rejected_population_advances_the_layout_attempt()->Result<(),String>{
    let mut attempts=vec![];
    let p=generate_with_population_check("62",5,None,&[],true,true,true,false,|p|{
        attempts.push(p["geometry_retry"].as_u64().expect("native attempt index"));
        Ok(attempts.len()>1)
    })?;
    assert_eq!(attempts.len(),2);
    assert!(attempts[1]>attempts[0]);
    assert_eq!(p["geometry_retry"].as_u64(),Some(attempts[1]));
    Ok(())
}
