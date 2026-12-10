use corpse_core::{startup,man_eating_plant};
fn main()->Result<(),String>{
    let mut count=0;
    let mut max=0;
    for seed in 0..12 {
        let mut r=startup::create_avatar_run_rooms_first_native(&format!("grove-live-{seed}"))?;
        startup::ensure_floors(&mut r,8)?;
        assert_eq!(r.rooms_first_plant_groves_birth.as_ref(),Some(&true));
        for f in &r.floors {
            let plants:Vec<_>=r.actors_at(f.depth).iter().filter(|a|man_eating_plant::is(a)).collect();
            max=max.max(plants.len());
            for a in plants {
                assert!(a.heartless.value_or(false));
                let i=a.y as usize*f.width()+a.x as usize;
                assert_eq!(f.tiles[i],"brush");
                count+=1;
            }
        }
        corpse_core::storage::validate(&r).map_err(|e|e.to_string())?;
    }
    assert!(count>0);
    println!("96 native floors: {count} plants, maximum {max} on one floor");
    Ok(())
}
