//! Revision33 additions. Frozen population and reward catalogs remain unchanged.
use crate::{Actor, Item, PartialStats, Run};
use std::sync::OnceLock;
pub const EEL_HISTORY: &str = "A snake-like predator which lurks in blood soaked waters, feeding on small prey which wander in.";
pub const EEL_INSPECTOR: &str = "A serpentine aquatic creature which lurks in the water.";
pub const SHARK_HISTORY: &str = "A deadly, apex predator of outside the flesh. A descendant of the demons which thrive down in this abyss.";
pub const SHARK_INSPECTOR: &str = "A deadly apex predator, made of muscle and teeth.";
pub const NIGHT_HISTORY: &str = "Terrible creatures of tentacle and sharp appendage. They skewer their victims with their tentacles, to drink their blood.";
pub const SKIN_HISTORY: &str = "Terrible creatures which devour their victims minds, taking their form.";
/// Approved factual reference copy; unlike Night/Skin histories, not a verbatim designer quote.
pub const QUEEN_HISTORY: &str = "Queens such as this take care of their nests, spawning new young and weaving royal jelly to nourish them.";
pub const DISGUISES: [&str;6] = ["rat", "blorb", "cave-bat", "shellback-beetle", "hemogoblin", "needleling"];
pub fn templates() -> &'static Vec<Actor> {
    static DATA: OnceLock<Vec<Actor>> = OnceLock::new();
    DATA.get_or_init(|| serde_json::from_str(include_str!("catalog/new-creatures-v33.json")).expect("revision33 new creatures"))
}
pub fn template(kind: &str) -> Option<&'static Actor> {
    templates().iter().find(|a| a.creature_kind.as_ref().is_some_and(|k|k==kind))
}
pub fn definition(a: &Actor) -> Option<&'static crate::enemy_traits::Definition> {
    static DATA: OnceLock<Vec<crate::enemy_traits::Definition>> = OnceLock::new();
    DATA.get_or_init(|| templates().iter().map(|a| crate::enemy_traits::Definition {
        bleeds: Some(true), id: a.creature_kind.as_ref().unwrap().clone(), name:a.name.clone(),
        glyph:a.glyph.clone(), color:a.color.clone(), abilities:a.abilities.clone(),
    }).collect()).iter().find(|d| a.creature_kind.as_ref()==Some(&d.id) || a.name==d.name)
}
pub fn heart_reward(kind:&str) -> Option<i32> { match kind {"eel"=>Some(1),"shark"|"night-crawler"|"skin-walker"=>Some(2),"saidribee-queen"=>Some(3),_=>None} }
pub fn danger(kind:&str) -> Option<f64> { match kind {"eel"=>Some(3.),"shark"=>Some(10.),"night-crawler"|"skin-walker"=>Some(12.),"saidribee-queen"=>Some(24.),_=>None} }
pub fn heart(a:&Actor,id:f64) -> Option<Item> {
    let d = definition(a)?;
    if d.id=="eel" {
        return Some(Item { id,name:"Eel <heart>".into(),kind:"heart".into(),glyph:";".into(),
            heart_creature_type:"Eel".to_owned().into(),exp:1.0.into(),energy:6.0.into(),
            effect:"1 blessing; restores 6 energy.".to_owned().into(),..Default::default() });
    }
    if d.id=="shark" {
        return Some(Item { id,name:"Shark <heart>".into(),kind:"heart".into(),glyph:";".into(),
            heart_creature_type:"Shark".to_owned().into(),exp:2.0.into(),energy:20.0.into(),
            effect:"2 blessings; restores 20 energy.".to_owned().into(),..Default::default() });
    }
    if d.id=="saidribee-queen" {
        // Exact existing Guardian reward pattern; only Queen identity is new.
        let guardian=&crate::population::catalog().actors["saidri-guardian"];
        let mut item=crate::inventory::heart_for(guardian,id).expect("authored Guardian heart");
        item.name="Saidribee Queen <heart>".into();
        item.heart_creature_type="Saidribee Queen".to_string().into();
        return Some(item);
    }
    let night=d.id=="night-crawler";
    Some(Item {id,name:format!("{} <heart>",d.name),kind:"heart".into(),glyph:";".into(),
        heart_creature_type:d.name.clone().into(), energy:25.0.into(),exp:2.0.into(),
        bonus:if night { PartialStats {offense:2.0.into(),..Default::default()} }
            else { PartialStats {perception:2.0.into(),..Default::default()} }.into(),
        effect:format!("2 blessings; +2 {}; restores 25 energy (provisional).",if night {"offense"} else {"perception"}).into(),
        ..Default::default() })
}
pub fn is_skin_walker(a:&Actor)->bool { a.creature_kind.as_ref().is_some_and(|k|k=="skin-walker") }
/// Fixed construction-time choice stored in serialized conditions, not presentation RNG.
pub fn initialize_disguise(a:&mut Actor) {
    if is_skin_walker(a) && !a.conditions.contains_key("skinWalkerDisguise") {
        let choice=(a.id as u64).wrapping_mul(2_654_435_761)%DISGUISES.len() as u64;
        a.conditions.insert("skinWalkerDisguise".into(),choice as f64);
    }
}
/// O(A + B*R), B<=2 player bodies; proximity alone never reveals through occlusion.
/// Caller must independently gate actor visibility. No RNG or simulation mutation.
pub fn disguise_kind<'a>(r:&Run,a:&'a Actor)->Option<&'static str> {
    if r.simulation_revision.value_or(29.)<33. || !is_skin_walker(a) { return None; }
    let revealed=crate::half_here::origins(r).iter().any(|body| !body.dead.value_or(false) && body.hp>0.
        && (body.x-a.x).abs().max((body.y-a.y).abs())<=2.
        && crate::vision::line_of_sight(r,body,a)
        && crate::vision::detection_chance(r,body,a)>0.);
    if revealed { return None; }
    let n=a.conditions.get("skinWalkerDisguise").copied().unwrap_or(0.) as usize;
    Some(DISGUISES[n%DISGUISES.len()])
}

#[cfg(test)]
mod aquatic_tests {
    use crate::{combat, engine, population, travel, Run};
    #[test]
    fn eel_spawn_and_swimming_contract() {
        let mut r: Run = serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision=52.0.into();
        r.danger_hearts_birth=true.into();
        let id=r.next_id;
        let mut rng=crate::rng::GenerationRng::new(5);
        let w=r.floor().unwrap().width();
        let at=10*w+11;
        let mut next=id;
        let f=r.floor_mut().unwrap();
        f.tiles[at]="floor".into();
        assert!(population::create_population_actor_revision(&mut next,f,"eel",at,false,&mut rng,52.).is_err());
        assert_eq!(next,id);
        f.tiles[at]="water".into();
        f.tiles[at+1]="shallow-water".into();
        f.tiles[at+2]="floor".into();
        let a=population::create_population_actor_revision(&mut next,f,"eel",at,false,&mut rng,52.).unwrap();
        assert_eq!(a.glyph,"e");
        assert_eq!((a.hp,a.stats.accuracy,a.stats.dodge,a.stats.dr),(36.,26.,28.,0.));
        assert_eq!(combat::creature_attack_base(52.,&a,a.stats.offense),10.);
        assert!(a.abilities.iter().any(|x|x=="enemy:beast:fast"));
        assert_eq!(engine::condition(&a,"underwater"),1.);
        assert!(!travel::habitat_valid(f,&a,13.,10.));
        assert!(travel::habitat_valid(f,&a,12.,10.));
        r.actors_at_mut(r.depth).push(a);
        let result=engine::move_actor(&mut r,id,1.,0.,false);
        assert!(result.is_ok(),"{result:?}");
        let a=engine::actor(&r,id).unwrap();
        assert_eq!(a.x,12.);
        assert_eq!(engine::condition(a,"underwater"),1.);
        assert_eq!(crate::inventory::dropped_heart(&r,a,900.).unwrap().exp.as_ref(),Some(&1.));
    }

    #[test]
    fn shark_surface_habitat_stats_and_heart() {
        let mut r: Run = serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision=52.0.into();
        r.danger_hearts_birth=true.into();
        let id=r.next_id;
        let mut next=id;
        let mut rng=crate::rng::GenerationRng::new(5);
        let w=r.floor().unwrap().width();
        let at=10*w+11;
        let f=r.floor_mut().unwrap();
        assert!(population::create_actor_revision("shark",id,11.,10.,false,51.).is_err());
        f.tiles[at]="floor".into();
        assert!(population::create_population_actor_revision(&mut next,f,"shark",at,false,&mut rng,52.).is_err());
        f.tiles[at]="water".into();
        let mut ichor=vec![0.;f.tiles.len()];
        ichor[at]=1.;
        f.ichor=ichor.into();
        assert!(population::create_population_actor_revision(&mut next,f,"shark",at,false,&mut rng,52.).is_err());
        assert_eq!(next,id);
        f.ichor=vec![0.;f.tiles.len()].into();
        f.tiles[at+1]="shallow-water".into();
        f.tiles[at+2]="floor".into();
        let a=population::create_population_actor_revision(&mut next,f,"shark",at,false,&mut rng,52.).unwrap();
        assert_eq!((&*a.name,&*a.glyph),("Shark","S"));
        assert_eq!((a.hp,a.stats.accuracy,a.stats.dodge,a.stats.dr),(76.,30.,18.,1.));
        assert_eq!(combat::creature_attack_base(52.,&a,a.stats.offense),18.);
        assert_eq!(engine::condition(&a,"underwater"),0.);
        assert!(travel::habitat_valid(f,&a,12.,10.));
        assert!(!travel::habitat_valid(f,&a,13.,10.));
        r.actors_at_mut(r.depth).push(a);
        r.next_id=next;
        engine::move_actor(&mut r,id,1.,0.,false).unwrap();
        let a=engine::actor(&r,id).unwrap();
        assert_eq!((a.x,engine::condition(a,"underwater")),(12.,0.));
        let i=crate::inventory::dropped_heart(&r,a,900.).unwrap();
        assert_eq!((i.exp.as_ref(),i.energy.as_ref()),(Some(&2.),Some(&20.)));
        crate::validation::validate(&r).unwrap();
    }
}
