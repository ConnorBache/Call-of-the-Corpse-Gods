use corpse_core::{startup, storage};

fn main() {
    let mut total=0;
    for seed in ["62", "1", "17", "101", "435", "999"] {
        let mut r=startup::create_avatar_run_rooms_first_native(seed).unwrap();
        startup::ensure_floors(&mut r,40).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        storage::validate(&r).unwrap();
        assert_eq!(r.floors.len(),40);
        let mut pairs=0;
        for f in &r.floors {
            let actors=r.actors_at(f.depth);
            let mut shells=std::collections::HashSet::new();
            for inventor in actors.iter().filter(|a|a.creature_kind.as_ref().is_some_and(|s|s=="hemogoblin-inventor")
                || a.abilities.iter().any(|s|s=="enemy:beast:inventor")) {
                let id=inventor.conditions["monsterLinkedMechId"];
                let m=actors.iter().find(|a|a.id==id).unwrap();
                assert!(corpse_core::monster_inventor::is_mech(m));
                assert_eq!(m.conditions["monsterLinkedInventorId"],inventor.id);
                assert!(shells.insert(id.to_bits()));
                assert_eq!(actors.iter().filter(|a|a.x==m.x&&a.y==m.y&&
                    !a.dead.value_or(false)&&!corpse_core::dreamwalking::dream_actor(&r,a)).count(),1);
                pairs+=1;
            }
        }
        total+=pairs;
        println!("seed {seed}: 40 floors, {pairs} linked Inventor/Mech pairs");
    }
    assert!(total>0);
    println!("240 native floors, {total} Inventor/Mech pairs");
}
