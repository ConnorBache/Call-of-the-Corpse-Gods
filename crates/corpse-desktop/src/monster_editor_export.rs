//! Opt-in authoring export. Uses the same birth templates as the Bestiary.
use super::*;
use corpse_core as core;
use serde_json::{json, Value};
use std::collections::BTreeSet;

const REVISION: f64 = 52.;

fn source(kind: &str, note: &str, content: &[usize], playable: &[usize], basis: &str) -> Value {
    json!({"kind":kind,"note":note,"game_floors":playable,"content_depths":content,"basis":basis})
}

fn physical(content: &[usize]) -> Vec<usize> {
    (1..=20).filter(|&d|content.contains(&(core::fast_mode::content_depth(d as u32) as usize))).collect()
}

fn profile(actor: &core::Actor) -> Value {
    let ability_ids=core::enemy_traits::enemy_traits(actor).into_iter().chain(actor.abilities.iter().cloned()).collect::<BTreeSet<_>>();
    let abilities: Vec<_> = ability_ids.iter().map(|id| match core::enemy_traits::catalog().abilities.get(id) {
        Some(a) => json!({"id":id,"name":a.name,"description":a.description,"energy_cost":a.cost,"passive":a.passive}),
        None => json!({"id":id,"name":null,"description":null,"energy_cost":null,"passive":null}),
    }).collect();
    let raw: BTreeMap<_,_> = actor.conditions.iter().filter(|(key,_)|key.starts_with("monster") || key.starts_with("weapon"))
        .map(|(k,v)|(k,*v)).collect();
    let [hp, energy, accuracy, melee, dodge, dr, perception]=actor_stat_values(actor,REVISION);
    json!({"stats":{"max_hp":hp,"max_energy":energy,"accuracy":accuracy,"melee_damage":melee,
        "dodge":dodge,"damage_reduction":dr,"perception":perception,"offense":actor.stats.offense,
        "defense":actor.stats.defense},"abilities":abilities,"mechanic_parameters":raw})
}

fn event_floors() -> Vec<usize> {
    (1..=20).filter(|&d|{
        let depth=core::fast_mode::content_depth(d as u32);
        let previous=if d==1 {0} else {core::fast_mode::content_depth(d as u32-1)};
        core::fast_mode::boss_depth(previous,depth).is_some()
    }).collect()
}

fn placements(entry: &Entry, ordinary: &[usize]) -> Vec<Value> {
    let id=entry.id.as_str();
    let mut sources=Vec::new();
    if !ordinary.is_empty() {
        let paired=core::population::catalog().pairs.values().any(|p|p==id);
        sources.push(source(if paired {"Paired"}else{"Ordinary"},if paired {"Spawned with its designated partner."} else {"Eligible in an ordinary roaming-group recipe; habitat, budget and placement still apply."},ordinary,&physical(ordinary),"Current dry / water roster union"));
    }
    let mut setups=BTreeSet::new();
    let mut regions=BTreeSet::new();
    let mut setup_ids=Vec::new();
    for setup in core::generation::setup_definitions() {
        if !(setup.kinds.iter().any(|k|k==id) || (id=="bastidion" && setup.id==24)) {continue;}
        setup_ids.push(setup.id.to_string());
        regions.extend(setup.biomes.iter().cloned());
        setups.extend((1..=40).filter(|d|core::generation::setup_eligible_at_depth_revision(setup,*d as u32,REVISION).unwrap_or(false)));
    }
    if id=="bastidion" { setups.retain(|d|birth_depths(entry,REVISION).contains(d)); }
    let setups:Vec<_>=setups.into_iter().collect();
    if !setups.is_empty() {
        let regions=regions.into_iter().collect::<Vec<_>>().join(", ");
        sources.push(source("Terrain", &format!("Eligible in at least one environmental setup. Regions: {}.", if regions.is_empty() {"varies"} else {&regions}),&setups,&physical(&setups),
            &format!("Current revisioned setup eligibility · stencil {}", setup_ids.join(", "))));
    }
    if id=="sphinx" {
        let content:Vec<_>=(12..=40).collect();
        sources.push(source("Sphinx chamber","Optional chamber placement is rolled and requires a suitable layout.",&content,&physical(&content),"Current Sphinx chamber generator"));
    }
    if entry.id.starts_with("zillennia:") {
        let depths:Vec<_>=event_floors().into_iter().filter(|&d|{
            let depth=core::fast_mode::content_depth(d as u32);
            core::population::zillennia_revision(depth,REVISION).is_ok_and(|a| a.zillennia_quality.as_ref().is_some_and(|q|entry.id==format!("zillennia:{q}")))
        }).collect();
        let content:Vec<_>=depths.iter().map(|&d|core::fast_mode::content_depth(d as u32) as usize).collect();
        sources.push(source("Godbeast event","Can be born if the scheduled Godbeast room is Zillennia. Quality comes from the destination content depth.",&content,&depths,"Fast-route milestones and current Zillennia birth templates"));
    } else if id.contains("ichor-") {
        let content:Vec<_>=(1..=40).filter(|&d|core::ichor::eligible_fish_kinds(d as u32,REVISION).contains(&id)).collect();
        let floors:Vec<_>=physical(&content).into_iter().filter(|d|event_floors().contains(d)).collect();
        sources.push(source("Ichor event","Can emerge after opening Mercuria’s well, if this floor's eligible fish roster and spawn conditions allow it.",&content,&floors,"Current Mercuria milestones and Ichor well spawn predicates"));
    }
    if matches!(id,"saidribee-queen"|"short-saidri"|"saidri-guardian") {
        let content=[28,29,31,32,33,34];
        sources.push(source("Nest","Seed selects one eligible Nest depth; geometry and region matter.",&content,&physical(&content),"Current Nest placement and inhabitants"));
    }
    for s in &entry.sources {
        if s.kind=="summoned" {
            sources.push(source("Summoned",&s.text,&[],&[],"Bestiary source; actual floor depends on summoner and encounter"));
        } else if (s.kind=="terrain" && setups.is_empty() && id!="sphinx") || (s.kind=="conditional" && id!="saidribee-queen") {
            sources.push(source("Conditional",&s.text,&entry.conditional_depths,&[],"Bestiary source; floor list is authored content metadata, not a live-route guarantee"));
        }
    }
    sources
}

#[test]
#[ignore = "Opt-in authoring export; set CORPSE_MONSTER_EXPORT"]
fn export_current_monster_profiles() {
    let path=std::env::var_os("CORPSE_MONSTER_EXPORT").expect("CORPSE_MONSTER_EXPORT must name a file");
    let catalog:Catalog=serde_json::from_str(include_str!("../assets/manual.json")).unwrap();
    let mut profiles=Vec::new();
    let ordinary_by_depth:Vec<_>=(1..=40).map(|d| {
        [false,true].into_iter().flat_map(|water|core::ordinary_roster::candidates_revision(d,water,REVISION).unwrap())
            .flat_map(|profile|profile.kinds.iter()).collect::<BTreeSet<_>>()
    }).collect();
    for entry in &catalog.entries {
        let ordinary:Vec<_>=(1..=40).filter(|d|ordinary_by_depth[*d-1].contains(&entry.id)).collect();
        let appearance=placements(entry,&ordinary);
        let mut births: Vec<(Value, Vec<usize>)>=Vec::new();
        let mut depths=birth_depths(entry,REVISION);
        if depths.is_empty() {depths.push(1);}
        let mut current_name=entry.name.clone();let mut current_glyph=entry.glyph.clone();let mut current_color=entry.color.clone();
        for depth in depths {
            let Some(mut actor)=birth_actor(entry,depth,REVISION) else {continue;};
            core::revision50_creature_identity::apply_actor(&mut actor);
            current_name=actor.name.clone();current_glyph=actor.glyph.clone();current_color=actor.color.clone();
            let prof=profile(&actor);
            if let Some((_,known))=births.iter_mut().find(|(v,_)|*v==prof) {known.push(depth);}
            else {births.push((prof,vec![depth]));}
        }
        let mechanics:Vec<_>=entry.mechanics.iter().map(|m|json!({"name":m.name,"text":m.text,"cost":m.cost})).collect();
        let forms:Vec<_>=entry.forms.iter().map(|f|json!({"label":f.label,"description":f.description})).collect();
        profiles.push(json!({"id":entry.id,"name":current_name,"glyph":current_glyph,"color":current_color,
            "family":entry.family,"description":entry.description,"natural_history":entry.natural_history,
            "forms":forms,"mechanics":mechanics,"appearances":appearance,
            "profiles":births.into_iter().map(|(p,ds)|json!({"template_content_depths":ds,"body":p})).collect::<Vec<_>>()
        }));
    }
    let boss=core::finale::administrator_revision(0.,0.,0.,REVISION);
    profiles.push(json!({"id":core::finale::BOSS_KIND,"name":boss.name,"glyph":boss.glyph,"color":boss.color,
        "family":"Finale","description":"The creature responsible for this chaos. Kill it and bring an end to this madness!",
        "mechanics":[{"name":"Collapse","text":"Killing her starts the dungeon collapse.","cost":null}],
        "forms":[],"appearances":[source("Finale","Fixed final-floor boss.",&[40],&[20],"Current finale constructor")],
        "profiles":[{"template_content_depths":[40],"body":profile(&boss)}]}));
    for tier in 0..8 {
        let from=1+tier*5; let to=from+4;
        let content:Vec<_>=(from..=to).collect();
        let a=core::phantasmii_generation::nightmare_revision(from as u32,0.,0.,0.,REVISION);
        profiles.push(json!({"id":format!("phantasmii-nightmare:{}",tier+1),"name":a.name,"glyph":a.glyph,"color":a.color,
            "family":"Dream realm","description":"","mechanics":[],"forms":[],
            "appearances":[source("Dream realm","Generated every floor; only encountered in the dream world.",&content,&physical(&content),"Phantasmii dream population and current content routing")],
            "profiles":[{"template_content_depths":content,"body":profile(&a)}]}));
    }
    let a=core::ahvamitt::actor_revision(0.,0.,0.,REVISION);
    let floors=event_floors();let content:Vec<_>=floors.iter().map(|&d|core::fast_mode::content_depth(d as u32) as usize).collect();
    profiles.push(json!({"id":"ahvamitt","name":a.name,"glyph":a.glyph,"color":a.color,"family":"Godbeast",
        "description":core::ahvamitt::DESCRIPTION,"mechanics":[{"name":"Trickster","text":"Invulnerable neutral actor. Finding Ahvamitt three times earns the mask.","cost":null}],"forms":[],
        "appearances":[source("Godbeast event","Only if the selected Godbeast room is Ahvamitt.",&content,&floors,"Current Godbeast schedule and Ahvamitt constructor")],
        "profiles":[{"template_content_depths":content,"body":profile(&a)}]}));
    assert_eq!(profiles.len(),catalog.entries.len()+10);

    assert_eq!(profiles.iter().filter(|p|p["id"]=="rat" && p["profiles"][0]["body"]["stats"]["max_hp"].is_number()).count(),1);
    std::fs::write(path,serde_json::to_vec(&profiles).unwrap()).unwrap();
}
