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
        let a = crate::ability_ui::observe_detail(&run,&ability.id);
        rows.push(json!({"id":format!("ability.{}.description",a.id),
            "kind":"Ability Right Click","label":a.name,"old":a.description.split("\nUnavailable: ").next().unwrap(),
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

#[test]
fn bulk_right_click_copy_is_exact_and_presentation_only() {
    let mut run = corpse_core::startup::create_avatar_run("0-5-11:text-editor-copy").unwrap();
    let (x,y) = (run.player.x,run.player.y);
    corpse_core::engine::dispatch(&mut run, &Command::Rally { x,y }).unwrap();
    let copy: std::collections::HashMap<String,String> = serde_json::from_str(
        include_str!("../assets/ability-right-click-copy-r52.json")).unwrap();
    assert_eq!(copy.len(), 36);
    let before=serde_json::to_vec(&run).unwrap();
    for (id, expected) in &copy {
        assert!(progression::definition_for_revision(52., id).is_some());
        let detail=crate::ability_ui::observe_detail(&run,id);
        let standard=crate::ability_ui::observe(&run,id);
        let expected = match id.as_str() {
            "kative-bottomless-pack" => "Increase your amulet carrying capacity by 2.",
            "kative-tinker" => corpse_core::progression::definition_for_run(&run,id).unwrap().description.as_str(),
            _ => expected.as_str(),
        };
        assert_eq!(detail.description.split("\nUnavailable: ").next(), Some(expected), "{id}");
        assert_eq!(detail.description.rsplit_once("\nUnavailable: ").map(|x| x.1),
            standard.description.rsplit_once("\nUnavailable: ").map(|x| x.1), "{id}");
        assert_eq!((detail.name,detail.cost,detail.mode,detail.active,detail.reserve),
            (standard.name,standard.cost,standard.mode,standard.active,standard.reserve), "{id}");
    }
    assert_eq!(serde_json::to_vec(&run).unwrap(), before);
    run.execute_rules_from=corpse_core::Field::Null;
    let id="shrail-execute";
    assert_eq!(crate::ability_ui::observe_detail(&run,id).description,
        crate::ability_ui::observe(&run,id).description);
    run.simulation_revision=51.0.into();
    let id="pelian-never-surrender";
    assert_eq!(crate::ability_ui::observe_detail(&run,id).description,
        crate::ability_ui::observe(&run,id).description);
}
