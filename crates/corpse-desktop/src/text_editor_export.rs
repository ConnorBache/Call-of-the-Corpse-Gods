//! Developer-only snapshot of the actual R52 ability and jewelry presentation.
use corpse_core::{Command, Item, progression};
use serde_json::{Value, json};

#[test]
#[ignore = "Opt-in authoring export; set CORPSE_TEXT_EXPORT"]
fn export_current_game_text() {
    let path = std::env::var_os("CORPSE_TEXT_EXPORT").expect("CORPSE_TEXT_EXPORT must name a file");
    let mut run = corpse_core::startup::create_avatar_run("0-5-11:text-editor").unwrap();
    let (x,y) = (run.player.x,run.player.y);
    corpse_core::engine::dispatch(&mut run, &Command::Rally { x,y }).unwrap();
    let mut rows: Vec<Value> = Vec::new();
    for ability in progression::catalog_for_revision(52.) {
        let a = crate::ability_ui::observe(&run,&ability.id);
        rows.push(json!({"id":format!("ability.{}.description",a.id),
            "kind":"Ability Right Click","label":a.name,"old":a.description,
            "source":"crates/corpse-desktop/src/ability_ui.rs · current ability presentation"}));
        rows.push(json!({"id":format!("ability.{}.name",a.id),
            "kind":"Names","label":format!("Ability · {}",a.name),"old":a.name,
            "source":"crates/corpse-desktop/src/ability_ui.rs · current ability presentation"}));
    }
    let roster = include_str!("../../corpse-core/src/equipment_generation_revision50.rs");
    for (kind, marker) in [("amulet","CURRENT_AMULETS"),("ring","CURRENT_RINGS")] {
        let list=roster.split_once(marker).unwrap().1.split_once("= [").unwrap().1.split_once("];").unwrap().0;
        let names:Vec<_>=list.split('"').skip(1).step_by(2).collect();
        assert_eq!(names.len(),10);
        for effect in names {
            let item=Item { kind:kind.into(), effect:effect.to_string().into(), ..Default::default() };
            let name=crate::pack::ground_name(&run,&item);
            let description=if kind=="amulet" {corpse_core::revision52_amulet_tiers::description(&run,&item)}
                else {corpse_core::revision50_rings::description_for_run(&run,&item).map(str::to_owned)}.unwrap();
            rows.push(json!({"id":format!("{kind}.{effect}.name"),"kind":"Names","label":format!("Jewelry · {name}"),"old":name,
                "source":"crates/corpse-desktop/src/pack.rs · ground name"}));
            rows.push(json!({"id":format!("{kind}.{effect}.description"),"kind":"Items","label":name,"old":description,
                "source":if kind=="amulet" {"crates/corpse-core/src/revision52_amulet_tiers.rs · tier 1 example"} else {"crates/corpse-core/src/revision50_rings.rs"}}));
        }
    }
    assert_eq!(rows.len(),184);
    assert!(rows.iter().all(|r| !r["old"].as_str().unwrap().is_empty()));
    std::fs::write(path,serde_json::to_vec(&rows).unwrap()).unwrap();
}
