//! Native raster and command-driven R52 action receipts; no screenshot mockups.
use super::*;
use corpse_core::Run;
use crate::render::View;
use corpse_core::events::{AnimationCue,Delivery,EventPoint,PresentationEvent,Stage};
fn event(key:&str,style:&str,stage:Stage,action:u32,cells:&[(f64,f64)])->PresentationEvent{
 let cells:Vec<_>=cells.iter().map(|&(x,y)|EventPoint{x,y}).collect();
 PresentationEvent{kind:"animation".into(),from:None,to:cells.last().cloned().unwrap_or(EventPoint{x:10.,y:10.}),glyph:None,color:None,label:None,depth:1.,
 animation:Some(AnimationCue{delivery:if stage==Stage::Travel&&(style.starts_with("bolt")||matches!(style,"ember"|"dart"|"glob")){if key=="shared"||key=="E61"{Delivery::Projectile}else{Delivery::Magic}}else{Delivery::Local},proposal:key.into(),style:style.into(),stage,action,cells,surface:None,item_id:None,hide_actor:None,arrival_steps:None})}
}
fn capture(p:&Painter,name:&str){if let Ok(dir)=std::env::var("CORPSE_ACTION_REVIEW"){std::fs::create_dir_all(&dir).unwrap();let f=std::fs::File::create(format!("{dir}/{name}.png")).unwrap();let mut enc=png::Encoder::new(f,p.width as u32,p.height as u32);enc.set_color(png::ColorType::Rgba);enc.set_depth(png::BitDepth::Eight);enc.write_header().unwrap().write_image_data(&p.pixels).unwrap();}}
#[test]fn action_animation_exact_cells_order_and_instant(){
 let route=[(2.,3.),(3.,3.),(15.,11.)];let mut fx=effects::Effects::default();
 let travel=event("A01","bolt",Stage::Travel,0,&route);
 fx.add(vec![event("A01","bolt",Stage::Health,0,&route[2..]),travel.clone(),event("E70","collapse",Stage::Death,0,&route[2..])],1.,1.,0.,false);
 assert_eq!(fx.cues.len(),1);assert_eq!(fx.cues[0].event,travel);
 for time in [0.,30.,80.,130.]{for t in effects::tiles(&fx.cues[0],time,false){assert!(route.contains(&(t.x as f64,t.y as f64)));}}
 fx.configure_motion(true,true);fx.add(vec![travel],2.,1.,400.,false);
 assert_eq!(fx.cues[0].started,400.);assert_eq!(fx.cues[0].event.animation.as_ref().unwrap().cells.len(),1);
}

#[test]fn action_animation_families_use_uniform_tile_light_not_vector_art(){
 let styles=["slash","puncture","droplet","venom-two","venom-four","bracket","root","speed","eye","shield","cracked-shield","bolt","slab","miss","rejected","gear","ember","stitch","dip","dissolve","diamond","mask","split-ring","crossed-ring","wave","sound"];
 let mut p=Painter::new();let mut expected=Painter::new();
 expected.clear([22,23,29]);expected.blend_rect(20,20,60,60,[220,190,120],58);
 for style in styles {p.clear([22,23,29]);action_marks::paint(&mut p,&action_marks::Mark{style:style.into(),progress:600,direction:Some((1,1))},20,20,60,60,[220,190,120],0.9);assert_eq!(p.pixels,expected.pixels,"decorative geometry for {style}");}
 capture(&p,"light-only-feedback-tile");
}

fn room()->Run{
 let mut r:Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();r.simulation_revision=52.0.into();r.next_id=1000.;r.player.x=10.;r.player.y=10.;r.player.hp=100.;r.player.max_hp=100.;r.player.energy=200.;r.player.abilities=vec!["isheilah-spellslinger".into()];r.player.active.clear();r.player.conditions.clear();r.player.conditions.insert("allSeeingReveal".into(),1.);r.player.conditions.insert("allSeeingDepth".into(),r.depth);r.inventory.clear();r.actors.clear();r.ground.clear();for d in r.floors.iter().map(|f|f.depth).collect::<Vec<_>>(){r.actors_at_mut(d);r.ground_at_mut(d);}r.offers.clear();let f=r.floor_mut().unwrap();f.tiles.fill("floor".into());f.lights.fill(100.);f.seen.fill(true);f.doors=Field::Missing;f.environment=Field::Missing;f.portals=Field::Missing;f.non_euclidean=Field::Missing;f.godbeast_event=Field::Missing;
 let mut a=corpse_core::population::create_actor_revision("rat",123.,14.,10.,false,52.).unwrap();a.hp=100.;a.max_hp=100.;r.actors_at_mut(r.depth).push(a);r
}
#[test]fn action_animation_actual_amulet_native_captures(){
 use corpse_core::revision50_amulet_effects::{self as a,Effect};
 for(kind,key,name)in [(Effect::Lightning,"A01","lightning"),(Effect::Firebolt,"A02","firebolt"),(Effect::Poison,"A03","poison"),(Effect::Iceblast,"A04","iceblast"),(Effect::Acid,"A05","acid"),(Effect::Blinking,"A06","blink")]{
  let mut r=room();r.inventory.push(a::make_amulet(kind,900.).unwrap());let target=if kind==Effect::Blinking{(12.,12.)}else{(14.,10.)};
  let out=corpse_core::engine::dispatch(&mut r,&Command::UseAt{id:900.,x:target.0,y:target.1}).unwrap();
  assert!(out.events.iter().any(|e|e.animation.as_ref().is_some_and(|a|a.proposal==key)),"actual command missing {key}");
  let saved=serde_json::to_vec(&r).unwrap();let view=observe::observe(&r);let mut fx=effects::Effects::default();fx.add(out.events,r.tick,r.depth,0.,false);
  let mut p=Painter::new();for(time,label)in [(50.,"travel"),(150.,"special"),(220.,"health"),(290.,"end")]{p.game_at(&view,"",false,0.);p.effects(&view,&fx.cues,time,false);capture(&p,&format!("{name}-{label}"));}
  p.game_at(&view,"",false,0.);p.effects(&view,&fx.cues,190.,true);capture(&p,&format!("{name}-reduced"));
  let mut pack=pack::PackView::observe(&r);pack.configure(&p,p.frame().map.tuple());p.game_at(&view,"",false,0.);pack.paint(&mut p);pack.paint_action_marks(&mut p,&fx.cues,180.);effects::paint_inventory_hud(&mut p,&view,&fx.cues,180.,true);capture(&p,&format!("{name}-pack-reserve"));
  assert_eq!(serde_json::to_vec(&r).unwrap(),saved);
 }
}

#[test]fn action_animation_busy_room_latency_and_interruption_are_bounded(){
 let mut fx=effects::Effects::default();let events=(0..200).flat_map(|action|[Stage::Travel,Stage::Impact,Stage::Special,Stage::Health,Stage::Death].map(move|stage|event("E70","collapse",stage,action,&[(2.,3.)]))).collect();
 fx.add(events,1.,1.,1000.,false);fx.defer_until_frame(1000.);assert!(fx.cues.is_empty());assert!(!fx.presentation_pending(1000.));
 fx.add(vec![event("P23","line-grow",Stage::Travel,0,&[(3.,3.)])],2.,1.,1100.,false);assert_eq!(fx.cues.len(),1);
 fx.add(vec![],2.,1.,1101.,true);assert!(fx.cues.is_empty());
}

#[test]fn action_animation_actual_potion_remainder_and_consumed_row_captures(){
 let mut r=room();r.player.abilities=vec!["isheilah-tools-of-the-trade".into(),"kative-bottomless-pack".into()];r.actors.clear();r.inventory.push(corpse_core::Item{id:900.,kind:"potion".into(),name:"Potion of Healing".into(),effect:"healing".to_string().into(),identified:true.into(),..Default::default()});
 for label in ["potion-retained-half","potion-consumed-half"]{
  let out=corpse_core::engine::dispatch(&mut r,&Command::Use{id:900.}).unwrap();assert!(out.events.iter().any(|e|e.animation.as_ref().is_some_and(|a|a.proposal=="P66")));
  let mut fx=effects::Effects::default();fx.add(out.events,r.tick,r.depth,0.,false);let view=observe::observe(&r);let mut p=Painter::new();p.game_at(&view,"",false,0.);let mut pack=pack::PackView::observe(&r);pack.configure(&p,p.frame().map.tuple());pack.paint(&mut p);pack.paint_action_marks(&mut p,&fx.cues,180.);effects::paint_inventory_hud(&mut p,&view,&fx.cues,180.,true);capture(&p,label);
 }
}

#[test]fn action_animation_inventory_anchors_and_exact_god_color(){
 let r=room();let view=observe::observe(&r);
 for (width,height)in [(1280,800),(1600,900),(960,600)] {
  let mut p=Painter::new();p.resize(width,height);p.set_responsive_canvas(true);
  let mut cues=Vec::new();for (key,style,id)in [("A01","reserve-drain",Some(900.)),("A01","energy-drain",None),("P65","spark-god-11",Some(900.))] {
   let mut e=event(key,style,Stage::Special,0,&[]);let a=e.animation.as_mut().unwrap();a.surface=Some("inventory".into());a.item_id=id;cues.push(e);
  }
  let mut fx=effects::Effects::default();fx.add(cues,1.,1.,0.,false);
  assert!(effects::inventory_marks(&fx.cues,80.).iter().any(|(_,m,c,_)|m.style=="spark-god-11"&&*c==ability_ui::god_color(11)));
  let energy=effects::inventory_hud_anchor(&p,&action_marks::Mark{style:"energy-drain".into(),progress:500,direction:None});let bar=p.hud_tracks().vital(1);assert!(bar.contains(energy.0+12,energy.1+12));
  let pack_anchor=effects::inventory_hud_anchor(&p,&action_marks::Mark{style:"pack-capacity".into(),progress:500,direction:None});assert_eq!(p.toolbar_action(pack_anchor.0+12,pack_anchor.1+12),Some(game_hud::POTIONS));
  p.game_at(&view,"",false,0.);effects::paint_inventory_hud(&mut p,&view,&fx.cues,80.,false);capture(&p,&format!("hud-closed-pack-{width}x{height}"));
  let mut pack=pack::PackView::observe(&r);pack.configure(&p,p.frame().map.tuple());pack.paint(&mut p);pack.paint_action_marks(&mut p,&fx.cues,80.);effects::paint_inventory_hud(&mut p,&view,&fx.cues,80.,true);capture(&p,&format!("hud-open-pack-{width}x{height}"));
 }
}
#[test]fn action_animation_actual_control_amulet_native_captures(){
 for(effect,key)in [("beckoning","A07"),("discord","A08"),("obstruction","A09"),("roots","A10"),("teleportation","A11"),("floods","A12")]{
  let mut r=room();let mut item=corpse_core::revision50_amulet_effects::make_amulet(corpse_core::revision50_amulet_effects::Effect::Lightning,900.).unwrap();item.effect=effect.to_string().into();item.name=corpse_core::revision50_control_amulets::display_name(&item).unwrap().into();r.inventory.push(item);
  let (x,y)=if effect=="obstruction"{(13.,10.)}else{(14.,10.)};let out=corpse_core::engine::dispatch(&mut r,&Command::UseAt{id:900.,x,y}).unwrap();assert!(out.events.iter().any(|e|e.animation.as_ref().is_some_and(|a|a.proposal==key)),"{effect}");let view=observe::observe(&r);let mut fx=effects::Effects::default();fx.add(out.events,r.tick,r.depth,0.,false);let mut p=Painter::new();
  for(time,label)in [(50.,"travel"),(150.,"special"),(220.,"health"),(290.,"end")]{p.game_at(&view,"",false,0.);p.effects(&view,&fx.cues,time,false);capture(&p,&format!("{effect}-{label}"));}
 }
}
#[test]fn action_animation_arrival_and_departure_highlights_are_removed(){
 for style in ["unfold","unfold-moon","mask-unfold","bracket-unfold","fold","fold-moon","mask-iris"] {
  let mut e=event("P13",style,Stage::Travel,0,&[(2.,3.),(15.,11.)]);e.glyph=Some("@").map(str::to_owned);
  let mut fx=effects::Effects::default();fx.add(vec![e],1.,1.,0.,false);assert!(fx.cues.is_empty());assert!(!fx.presentation_pending(0.));
 }
}

#[test]fn action_animation_duel_boundary_stays_at_original_anchor(){
 let mut r=room();r.player.abilities.push("pelian-fated-duel".into());r.player.active.push("pelian-fated-duel".into());for(k,v)in[("r50DuelX",11.),("r50DuelY",10.),("r50DuelDepth",r.depth)]{r.player.conditions.insert(k.into(),v);}
 let before=observe::observe(&r);let edges=|v:&View|v.cells.iter().filter(|c|c.duel_edges.iter().any(|&e|e)).map(|c|((c.x,c.y),c.duel_edges)).collect::<Vec<_>>();assert!(!edges(&before).is_empty());r.actors_at_mut(r.depth)[0].x=17.;let after=observe::observe(&r);assert_eq!(edges(&before),edges(&after));let mut p=Painter::new();p.game_at(&after,"",false,2000.);capture(&p,"duel-persistent-original-boundary");r.player.active.clear();assert!(edges(&observe::observe(&r)).is_empty());
}
#[test]fn action_animation_plane_crossfade_is_observed_only_and_interruptible(){
 let r=room();let mut before=observe::observe(&r);let mut after=observe::observe(&r);before.cells.retain(|c|c.x<13);after.cells.retain(|c|c.x>=13);let mut p=Painter::new();let mut hashes=Vec::new();
 for age in [0.,125.,249.,250.] {p.game_at(&after,"",false,0.);p.plane_crossfade(&before,age);hashes.push(crc32fast::hash(&p.pixels));capture(&p,&format!("plane-crossfade-{}",age as i32));}assert_eq!(hashes[0],hashes[1]);assert_eq!(hashes[2],hashes[3]);
 let mut fx=effects::Effects::default();fx.plane_changed(before,100.);assert!(!fx.animate(200.));fx.add(vec![],1.,1.,210.,false);assert!(fx.plane_transition.is_none());fx.configure_motion(true,false);fx.plane_changed(observe::observe(&r),300.);assert!(fx.plane_transition.is_none());fx.configure_motion(false,true);fx.plane_changed(observe::observe(&r),300.);assert!(fx.plane_transition.is_none());
}
#[test]fn action_animation_real_dreamwalk_and_wake_crossfade_captures(){
 let mut r=room();r.actors_at_mut(r.depth).clear();r.dreamwalking=corpse_core::dreamwalking::State{unlocked:true,depth:r.depth,..Default::default()}.into();let mut engine=temporal::Engine::new(r).unwrap();let mut fx=effects::Effects::default();let mut p=Painter::new();
 for (id,label)in [(corpse_core::dreamwalking::DREAMWALK_ID,"dream-enter"),(corpse_core::dreamwalking::DREAMWALK_ID,"dream-wake")] {
  dispatch(&mut engine,&mut fx,100.,&Command::Ability{id:id.into(),target:Field::Missing,x:Field::Missing,y:Field::Missing}).unwrap();assert!(fx.plane_transition.is_none(),"{label}");let view=observe::observe(&engine.run);
  for age in [0.,125.,250.] {p.game_at(&view,"",false,0.);p.plane_crossfade(&view,age);capture(&p,&format!("{label}-{}",age as i32));}
 }
}
#[test]fn action_animation_symbolic_endpoint_highlights_are_removed(){
 for style in ["droplet-return","arc-redirect","arc-swap-forward","stitch-thought","notch-target","fracture-trait:enemy:beast:venom","wave-advance","speed-push"] {
  let e=event("P68",style,Stage::Special,0,&[(2.,3.),(15.,11.)]);
  let mut fx=effects::Effects::default();fx.add(vec![e],1.,1.,0.,false);assert!(fx.cues.is_empty());assert!(!fx.travel_pending(0.));
 }
}

#[test]fn action_animation_reaction_and_commandment_use_local_light(){
 let mut r=room();r.player.abilities=vec!["isheilah-quick-hand".into()];r.player.active=r.player.abilities.clone();r.player.reactions=0.0.into();let view=observe::observe(&r);let mut p=Painter::new();p.game_at(&view,"",false,0.);let a=p.reaction_action_anchor(&view,"reaction-spent");assert!(a.1>=p.game_ability_top());let mut e=event("P16","reaction-spent",Stage::Special,0,&[]);e.animation.as_mut().unwrap().surface=Some("inventory".into());let mut fx=effects::Effects::default();fx.add(vec![e],1.,1.,0.,false);effects::paint_inventory_hud(&mut p,&view,&fx.cues,180.,false);capture(&p,"reaction-spent-actual-cost-row");
 let mut hashes=std::collections::HashSet::new();for style in ["wave-pressure","speed-commandment","stitch-grapple","reaction-spent","fracture-status:poisoned","fracture-status:slowed"] {p.clear([0,0,0]);action_marks::paint(&mut p,&action_marks::Mark{style:style.into(),progress:500,direction:Some((1,0))},30,30,60,60,[255,255,255],1.);hashes.insert(crc32fast::hash(&p.pixels));}assert_eq!(hashes.len(),1,"resource feedback must use one uniform tile-light primitive");
}

#[test]fn action_animation_tiled_crossfade_and_inventory_match_full_every_frame(){
 let r=room();let before=observe::observe(&r);let mut after=observe::observe(&r);after.cells.retain(|c|c.x>=12);
 let mut tiled=Painter::new();let mut full=Painter::new();let mut plan=render::tile_damage::TilePlanner::default();let mut track=tile_overlay::Tracker::default();plan.replace_view(None,&after,&tiled);
 let mut fx=effects::Effects::default();let mut e=event("A01","energy-drain",Stage::Special,0,&[]);e.animation.as_mut().unwrap().surface=Some("inventory".into());fx.add(vec![e],1.,1.,0.,false);fx.plane_changed(before,0.);
 for age in [0.,125.,180.,249.,250.,300.] {
  fx.prune(age);let mut panels=Vec::new();if fx.plane_transition.is_some(){let b=tiled.frame().map;panels.extend(tiled.logical_damage_rect(b.0,b.1,b.2,b.3));}if !effects::inventory_marks(&fx.cues,age).is_empty(){panels.extend(tiled.logical_damage_rect(tiled.hud_left(),40,tiled.logical_width()-tiled.hud_left(),662));}
  let state=tile_overlay::Frame{panels,redraw_panels:fx.redraw_panels(age),..Default::default()};for r in track.changes(&tiled,&state){plan.mark_native_rect(r);}tile_overlay::finish_dependencies(&mut tiled,&mut plan,&state);plan.paint_base(&mut tiled,&after,"",0.);if !tiled.tile_mask.is_empty(){if let Some(t)=fx.plane_transition.as_ref(){tiled.plane_crossfade(&t.before,age);}effects::paint_inventory_hud(&mut tiled,&after,&fx.cues,age,false);}tiled.tile_clip_enabled=false;
  full.game_at(&after,"",false,0.);if let Some(t)=fx.plane_transition.as_ref(){full.plane_crossfade(&t.before,age);}effects::paint_inventory_hud(&mut full,&after,&fx.cues,age,false);assert_eq!(crc32fast::hash(&tiled.pixels),crc32fast::hash(&full.pixels),"tile/full phase {age}");capture(&tiled,&format!("tile-crossfade-{}",age as i32));track.commit(state);plan.clear_frame();
 }
}

#[test]fn action_animation_inventory_normal_fades_reduced_and_instant_stay_static(){
 for (reduced,instant)in [(false,false),(true,false),(false,true)] {let mut fx=effects::Effects::default();fx.configure_motion(reduced,instant);let mut e=event("P66","split-potion",Stage::Special,0,&[]);e.animation.as_mut().unwrap().surface=Some("inventory".into());fx.add(vec![e],1.,1.,0.,false);let start=fx.cues[0].started;let a=effects::inventory_marks(&fx.cues,start+20.);let b=effects::inventory_marks(&fx.cues,start+90.);assert_eq!(a[0].1==b[0].1,reduced||instant);assert_eq!(a[0].3==b[0].3,reduced||instant);}
 let mut p=Painter::new();let mut hashes=Vec::new();for(style,t)in [("split-potion",100),("split-potion",900),("fade-potion",500),("reserve-rise",100),("reserve-rise",900)] {p.clear([0,0,0]);action_marks::paint(&mut p,&action_marks::Mark{style:style.into(),progress:t,direction:None},30,30,60,60,[255,255,255],1.);hashes.push(crc32fast::hash(&p.pixels));}assert!(hashes.iter().all(|h|*h==hashes[0]),"progress must not deform an inventory symbol");
}
#[test]fn action_animation_legacy_plane_dispatch_has_no_new_crossfade(){let mut r=room();r.simulation_revision=51.0.into();r.actors_at_mut(r.depth).clear();r.dreamwalking=corpse_core::dreamwalking::State{unlocked:true,depth:r.depth,..Default::default()}.into();let mut engine=temporal::Engine::new(r).unwrap();let mut fx=effects::Effects::default();dispatch(&mut engine,&mut fx,100.,&Command::Ability{id:corpse_core::dreamwalking::DREAMWALK_ID.into(),target:Field::Missing,x:Field::Missing,y:Field::Missing}).unwrap();assert!(corpse_core::dreamwalking::active(&engine.run));assert!(fx.plane_transition.is_none());}

#[test]fn action_animation_actual_ascend_departure_column_capture(){
 let mut r=room();r.depth=2.;r.actors_at_mut(1.).clear();r.floor_mut().unwrap().tiles.fill("floor".into());r.floor_mut().unwrap().lights.fill(100.);let (x,y)=(r.player.x as usize,r.player.y as usize);let f=std::sync::Arc::make_mut(&mut r.floors[0]);let w=f.width();f.tiles[y*w+x]="chasm".into();r.player.conditions.clear();r.player.abilities=vec!["anavani-ascend".into()];r.player.ability_reserves=Field::Missing;corpse_core::revision50_ability_energy::initialize_reserve(&mut r.player,"anavani-ascend",50.,50.).unwrap();let mut engine=temporal::Engine::new(r).unwrap();let mut fx=effects::Effects::default();dispatch(&mut engine,&mut fx,0.,&Command::Ability{id:"anavani-ascend".into(),target:Field::Missing,x:Field::Missing,y:Field::Missing}).unwrap();assert_eq!(engine.run.depth,1.);assert!(fx.plane_transition.is_none());let view=observe::observe(&engine.run);let mut p=Painter::new();for age in [0.,125.,250.]{p.game_at(&view,"",false,0.);p.scene_crossfade(&view,age,true);capture(&p,&format!("ascend-column-{}",age as i32));}
}

#[test]fn action_animation_actual_construction_and_removal_captures(){
 for mode in [1,2] {let mut r=room();r.actors_at_mut(r.depth).clear();r.player.abilities=vec![corpse_core::revision50_terrain::COGWORKS.into()];r.player.ability_reserves=Field::Missing;corpse_core::revision50_ability_energy::initialize_reserve(&mut r.player,corpse_core::revision50_terrain::COGWORKS,20.,20.).unwrap();
  for (selected,label,expected)in [(mode,if mode==1{"pit-build"}else{"wall-build"},if mode==1{"pit-sink"}else{"slab"}),(3,if mode==1{"pit-remove"}else{"wall-remove"},if mode==1{"pit-rise"}else{"slab-sink"})] {assert!(corpse_core::revision50_terrain::select_mode(&mut r,selected as f64));let out=corpse_core::engine::dispatch(&mut r,&Command::Ability{id:corpse_core::revision50_terrain::COGWORKS.into(),target:Field::Missing,x:13.0.into(),y:10.0.into()}).unwrap();assert!(out.events.iter().any(|e|e.animation.as_ref().is_some_and(|a|a.proposal=="P61"&&a.style==expected)));let view=observe::observe(&r);let mut fx=effects::Effects::default();fx.add(out.events,r.tick,r.depth,0.,false);let mut p=Painter::new();for age in [145.,235.]{p.game_at(&view,"",false,0.);p.effects(&view,&fx.cues,age,false);capture(&p,&format!("{label}-{}",age as i32));}}
 }
}

#[test]fn brogue_projectile_moves_one_glyph_on_exact_route_without_a_trail(){
 let route=[(2.,3.),(3.,3.),(15.,11.)];
 let mut e=event("shared","bolt",Stage::Travel,0,&route);e.glyph=Some("↑".into());
 let cue=effects::Cue{event:e,started:100.,held:false,static_marks:false};
 for (time,point) in [(100.,(2,3)),(140.,(3,3)),(180.,(15,11))] {
  let tiles=effects::tiles(&cue,time,false);assert_eq!(tiles.len(),1);let t=&tiles[0];assert_eq!((t.x,t.y),point);assert_eq!(t.glyph.as_deref(),Some("↑"));assert!(t.mark.is_none());
 }
 assert!(effects::tiles(&cue,99.,false).is_empty());assert!(effects::tiles(&cue,220.,false).is_empty());
 for time in [100.,150.,200.] {let tiles=effects::tiles(&cue,time,true);assert_eq!(tiles.len(),1);assert_eq!((tiles[0].x,tiles[0].y),(15,11));assert!(tiles[0].glyph.is_none());}
}
#[test]fn brogue_area_and_proc_feedback_are_exact_cell_lights(){
 for (key,style,stage) in [("A12","wave",Stage::Travel),("E03","fan-orange",Stage::Travel),("P01","bracket",Stage::Special),("E70","collapse",Stage::Death),("P65","gear",Stage::Special)] {
  let mut e=event(key,style,stage,0,&[(2.,3.),(3.,3.),(15.,11.)]);e.glyph=Some("@".into());let cue=effects::Cue{event:e,started:0.,held:false,static_marks:false};
  for time in [0.,30.,80.] {for t in effects::tiles(&cue,time,false){assert!(t.glyph.is_none()&&t.mark.is_none());assert!([(2,3),(3,3),(15,11)].contains(&(t.x,t.y)));}}
 }
}
#[test]fn brogue_plain_flashes_are_removed_but_ranged_travel_remains(){
 let mut fx=effects::Effects::default();let melee=||vec![event("shared","slash",Stage::Impact,0,&[(2.,3.)]),event("shared","puncture",Stage::Health,0,&[(2.,3.)])];
 fx.add(melee(),1.,1.,0.,false);assert!(fx.cues.is_empty());
 let mut proc=melee();proc.push(event("P01","bracket",Stage::Special,0,&[(2.,3.)]));fx.add(proc,2.,1.,0.,false);assert!(fx.cues.is_empty());
 let mut ranged=melee();ranged.push(event("shared","bolt",Stage::Travel,0,&[(1.,3.),(2.,3.)]));fx.add(ranged,3.,1.,0.,false);assert_eq!(fx.cues.len(),1);assert!(!fx.presentation_pending(80.),"removed impacts cannot extend travel");
}
#[test]fn brogue_actual_ordinary_move_and_melee_have_no_cosmetic_flourish(){
 let mut r=room();r.player.abilities.clear();r.actors_at_mut(r.depth).clear();
 let out=corpse_core::engine::dispatch(&mut r,&Command::Move{dx:0.,dy:1.}).unwrap();let mut fx=effects::Effects::default();fx.add(out.events,r.tick,r.depth,0.,false);assert!(fx.cues.is_empty());
 let mut enemy=corpse_core::population::create_actor_revision("rat",123.,r.player.x+1.,r.player.y,false,52.).unwrap();enemy.hp=1000.;enemy.max_hp=1000.;enemy.abilities.clear();enemy.conditions.insert("paralyzed".into(),100.);r.actors_at_mut(r.depth).push(enemy);
 let out=corpse_core::engine::dispatch(&mut r,&Command::Move{dx:1.,dy:0.}).unwrap();fx.add(out.events,r.tick,r.depth,0.,false);assert!(fx.cues.is_empty(),"ordinary melee must not gain hit/miss/health ornaments: {:?}",fx.cues.iter().map(|c|&c.event).collect::<Vec<_>>());
}
#[test]fn brogue_transition_never_repaints_outgoing_terrain_or_identity(){
 let r=room();let before=observe::observe(&r);let mut p=Painter::new();p.clear([9,10,11]);let pristine=p.pixels.clone();let cell=before.cells.iter().find(|c|c.actor_id==Some(before.player_id)).unwrap();let(cw,ch,ox,oy)=p.map_layout(before.width,before.height);let bounds=p.logical_damage_rect(ox+cell.x as i32*cw,oy+cell.y as i32*ch,cw,ch).unwrap();
 p.scene_crossfade(&before,100.,true);let mut changed=0;
 for(i,(a,b))in pristine.chunks_exact(4).zip(p.pixels.chunks_exact(4)).enumerate(){if a!=b{changed+=1;assert!(bounds.contains(i%p.width,i/p.width),"transition escaped the player tile");}}
 assert_eq!(changed,0);
}

#[test]fn brogue_tile_renderer_matches_full_for_travel_proc_impact_and_expiry(){
 let r=room();let view=observe::observe(&r);
 for reduced in [false,true] {
  let mut fx=effects::Effects::default();fx.configure_motion(reduced,false);
  fx.add(vec![event("A01","bolt",Stage::Travel,0,&[(10.,10.),(11.,10.),(14.,10.)]),event("A01","spark",Stage::Impact,0,&[(14.,10.)]),event("P01","bracket",Stage::Special,0,&[(10.,10.)])],r.tick,r.depth,0.,false);
  let(mut tiled,mut full)=(Painter::new(),Painter::new());let mut plan=render::tile_damage::TilePlanner::default();let mut track=tile_overlay::Tracker::default();plan.replace_view(None,&view,&tiled);
  for now in [0.,30.,70.,110.,140.,180.,220.,280.,350.] {
   let state=tile_overlay::Frame{effects:tile_overlay::effects(&tiled,&view,&fx.cues,now,reduced),..Default::default()};
   for r in track.changes(&tiled,&state){plan.mark_native_rect(r);}tile_overlay::finish_dependencies(&mut tiled,&mut plan,&state);plan.paint_base(&mut tiled,&view,"",0.);if !tiled.tile_mask.is_empty(){tiled.effects(&view,&fx.cues,now,reduced);}tiled.tile_clip_enabled=false;
   full.game_at(&view,"",false,0.);full.effects(&view,&fx.cues,now,reduced);assert!(tiled.pixels==full.pixels,"tile/full mismatch reduced={reduced} t={now}");
   capture(&full,&format!("brogue-projectile-{}-{now}",if reduced{"reduced"}else{"normal"}));track.commit(state);plan.clear_frame();
  }
 }
}

#[test]fn brogue_ranged_impact_does_not_require_a_disclosed_travel_route(){
 let mut fx=effects::Effects::default();fx.add(vec![event("shared-ranged","slash",Stage::Impact,0,&[(10.,10.)]),event("shared-ranged","puncture",Stage::Health,0,&[(10.,10.)])],1.,1.,0.,false);assert!(fx.cues.is_empty());assert!(!fx.presentation_pending(0.));
 for cue in &fx.cues{let tiles=effects::tiles(cue,cue.started+20.,false);assert_eq!(tiles.len(),1);assert!(tiles[0].glyph.is_none()&&tiles[0].mark.is_none());}
}

#[test]fn brogue_magic_advances_light_with_tapered_tail_without_a_glyph(){
 for key in ["A01","A02","A03","A05","E04","E08","E38","E47","E49"] {
  let e=event(key,"bolt",Stage::Travel,0,&[(2.,3.),(3.,3.),(15.,11.),(16.,11.),(17.,11.),(18.,11.)]);
  let cue=effects::Cue{event:e,started:0.,held:false,static_marks:false};
  let first=effects::tiles(&cue,0.,false);assert_eq!(first.len(),1);assert_eq!((first[0].x,first[0].y),(2,3));
  let second=effects::tiles(&cue,16.,false);assert_eq!(second.len(),2);assert!(second[1].light>second[0].light);
  for t in [0.,16.,32.,48.,64.,96.,120.] {let tiles=effects::tiles(&cue,t,false);assert!(tiles.iter().all(|p|p.glyph.is_none()&&p.mark.is_none()));assert!(tiles.len()<=4);}
  assert!(effects::tiles(&cue,64.,false).iter().all(|p|(p.x,p.y)!=(2,3)),"tail must retract");
  assert!(effects::tiles(&cue,160.,false).is_empty());
 }
}
#[test]fn brogue_long_routes_keep_per_cell_time_and_impacts_wait_for_arrival(){
 for (key,step) in [("shared",40.),("A02",16.)] {
  let route:Vec<_>=(0..30).map(|x|(x as f64,3.)).collect();let mut fx=effects::Effects::default();
  fx.add(vec![event(key,"bolt",Stage::Travel,0,&route),event(key,"spark",Stage::Impact,0,&route[29..])],1.,1.,0.,false);
  assert_eq!(fx.cues.len(),1);
  for i in [0,1,5,20,29] {let tiles=effects::tiles(&fx.cues[0],i as f64*step,false);assert_eq!(tiles.last().map(|p|p.x),Some(i));}
  let end=30.*step+if key=="shared"{0.}else{64.};
  assert_eq!(effects::duration(&fx.cues[0].event),end);
  assert!(fx.animate(end-1.));assert!(!fx.animate(end));assert!(!fx.presentation_pending(end));
 }
}
#[test]fn brogue_dispatch_time_never_consumes_unpainted_travel(){
 let mut fx=effects::Effects::default();fx.add(vec![event("A02","ember",Stage::Travel,0,&[(1.,3.),(2.,3.),(3.,3.)])],1.,1.,10.,false);
 fx.defer_until_frame(10.);fx.begin_frame(5000.);fx.prune(5000.);assert_eq!(fx.cues.len(),1);assert_eq!(fx.cues[0].started,5000.);
 assert_eq!(effects::tiles(&fx.cues[0],5000.,false)[0].x,1);fx.begin_frame(5100.);assert_eq!(fx.cues[0].started,5000.);
 fx.clear();fx.begin_frame(6000.);assert!(fx.cues.is_empty());
}

#[test]fn brogue_actual_arrows_and_thrown_bottles_keep_visible_glyph_flight(){
 for bottle in [false,true] {
  let mut r=room();r.player.abilities.clear();r.actors_at_mut(r.depth).clear();
  let command=if bottle {
   r.inventory.push(corpse_core::Item{id:900.,kind:"potion".into(),name:"Potion of Healing".into(),glyph:"!".into(),effect:"healing".to_string().into(),identified:true.into(),..Default::default()});
   Command::Throw{id:900.,x:20.,y:10.}
  } else {
   r.inventory.push(corpse_core::Item{id:900.,name:"Bow".into(),kind:"weapon".into(),damage:15.0.into(),ranged_weapon:"bow".to_string().into(),hands:2.0.into(),equipped:"hand1".to_string().into(),..Default::default()});
   r.inventory.push(corpse_core::Item{id:901.,name:"Arrow".into(),kind:"ammo".into(),effect:"arrows".to_string().into(),quantity:5.0.into(),..Default::default()});
   Command::Shoot{id:900.,x:20.,y:10.}
  };
  let mut engine=temporal::Engine::new(r).unwrap();let mut fx=effects::Effects::default();dispatch(&mut engine,&mut fx,0.,&command).unwrap();fx.begin_frame(0.);
  let cue=fx.cues.iter().find(|c|c.event.animation.as_ref().is_some_and(|a|a.delivery==Delivery::Projectile)).expect("physical flight receipt");
  assert_eq!(cue.event.glyph.as_deref(),Some(if bottle{"!"}else{"→"}));let a=cue.event.animation.as_ref().unwrap();assert!(a.cells.len()>5);
  let view=observe::observe(&engine.run);let mut painter=Painter::new();
  for i in [0,2,4,6] {let time=cue.started+i as f64*effects::PROJECTILE_CELL_MS;let tiles=effects::tiles(cue,time,false);assert_eq!(tiles.len(),1);assert_eq!(tiles[0].glyph,cue.event.glyph);
   fx.firebolt_terrain.prepare(&view,&fx.cues,time,false,&mut painter.firebolt_terrain);painter.game_at(&view,"",false,0.);painter.effects(&view,&fx.cues,time,false);capture(&painter,&format!("physical-{}-{i}",if bottle{"bottle"}else{"arrow"}));
  }
 }
}

#[test]
fn magic_brightness_preserves_routes_fades_and_reduced_motion() {
 let route=[(10.,10.),(11.,10.),(12.,10.)];
 for (key,style,strength) in [("A01","bolt",0.90),("A02","ember",0.62),("A03","dart",0.62),("A05","glob",0.62),("shared","bolt",0.32)] {
  let cue=effects::Cue{event:event(key,style,Stage::Travel,0,&route),started:0.,held:false,static_marks:false};
  for age in [0.,16.,32.,64.] {
   for t in effects::tiles(&cue,age,false) {
    assert_eq!(t.field_strength,strength);
    assert!(route.contains(&(t.x as f64,t.y as f64)));
    assert!(t.light>=0. && t.light<=0.95);
    assert_eq!(t.glyph.is_some(),key=="shared");
    assert!(t.mark.is_none());
   }
  }
  let tiles=effects::tiles(&cue,20.,true);assert_eq!(tiles.len(),1);
  assert_eq!((tiles[0].x,tiles[0].y),(12,10));
  assert_eq!(tiles[0].light,0.55);assert_eq!(tiles[0].field_strength,strength);
  assert!(tiles[0].glyph.is_none());
  assert!(effects::tiles(&cue,1000.,false).is_empty());
 }
}

#[test]
fn sequencing_descent_travel_flash_then_ground_changes() {
 let mut r=room(); r.player.abilities.clear(); r.actors_at_mut(r.depth).clear();
 r.inventory.push(corpse_core::Item{id:900.,kind:"potion".into(),name:"Potion of Descent".into(),glyph:"!".into(),effect:"descent".to_string().into(),identified:true.into(),..Default::default()});
 let mut engine=temporal::Engine::new(r).unwrap(); let mut fx=effects::Effects::default();
 let time=std::time::Instant::now();
 dispatch(&mut engine,&mut fx,0.,&Command::Throw{id:900.,x:20.,y:10.}).unwrap();
 eprintln!("sequenced descent dispatch {:?}",time.elapsed());
 fx.begin_frame(0.);
 let travel=fx.cues.iter().find(|c|c.event.animation.as_ref().is_some_and(|a|a.stage==Stage::Travel&&a.delivery==Delivery::Projectile)).unwrap();
 let action=travel.event.animation.as_ref().unwrap().action;
 let end=fx.cues.iter().filter(|c|c.event.animation.as_ref().is_some_and(|a|a.action==action)).map(|c|c.started+effects::duration(&c.event)).fold(0f64,f64::max);
 let flash_time=fx.cues.iter().find(|c|c.event.animation.as_ref().is_some_and(|a|a.action==action&&a.stage!=Stage::Travel)).map_or(end-1.,|c|c.started+18.);
 let tile=|v:&View|v.terrain_snapshot.as_ref().unwrap().cells[10*v.width+20].tile.clone();
 let final_view=observe::observe(&engine.run);
 assert_ne!(tile(&final_view).as_deref(),Some("floor"));
 for (now,label) in [(0.,"before"),(travel.started+80.,"travel"),(flash_time,"flash")] {
  let v=fx.sequence.view(now).expect("hold before impact ends"); assert_eq!(tile(v).as_deref(),Some("floor"));
  let mut p=Painter::new();p.game_at(v,"",false,0.);p.effects(v,&fx.cues,now,false);capture(&p,&format!("sequence-descent-{label}"));
 }
 let v=fx.sequence.view(end).unwrap_or(&final_view);assert_ne!(tile(v).as_deref(),Some("floor"));
 let mut p=Painter::new();p.game_at(v,"",false,0.);capture(&p,"sequence-descent-after");
}
#[test]
fn sequencing_actions_do_not_overlap() {
 let mut fx=effects::Effects::default();
 fx.add(vec![event("A01","bolt",Stage::Travel,1,&[(1.,1.),(2.,1.)]),event("A01","stitch",Stage::Health,1,&[(2.,1.)]),event("E18","bolt",Stage::Travel,2,&[(2.,1.),(1.,1.)])],1.,1.,0.,false);
 let first_end=fx.cues.iter().filter(|c|c.event.animation.as_ref().unwrap().action==1).map(|c|c.started+effects::duration(&c.event)).fold(0f64,f64::max);
 let next=fx.cues.iter().find(|c|c.event.animation.as_ref().unwrap().action==2).unwrap();assert!(next.started>=first_end);
}
#[test]
fn sequencing_intermediate_health_and_visibility_are_not_future_state() {
 let mut r=room(); r.player.hp=100.; let before=observe::observe(&r);
 r.player.hp=80.; let middle=observe::observe(&r);
 r.player.hp=50.; let after=observe::observe(&r);
 let mut fx=effects::Effects::default();
 fx.add(vec![event("P01","line-grow",Stage::Special,1,&[(10.,10.)]),event("E18","line-grow",Stage::Special,2,&[(10.,10.)])],1.,1.,0.,false);
 let end1=fx.cues[0].started+effects::duration(&fx.cues[0].event);
 let end2=fx.cues[1].started+effects::duration(&fx.cues[1].event);
 fx.sequence.capture(before,vec![corpse_core::events::PresentationFrame{action:1,observation:std::rc::Rc::new(middle)},corpse_core::events::PresentationFrame{action:2,observation:std::rc::Rc::new(after)}],&fx.cues,appearance_profile::Profile::defaults());
 assert_eq!(fx.sequence.view(0.).unwrap().hp,100.);
 assert_eq!(fx.sequence.view(end1).unwrap().hp,80.);
 assert_eq!(fx.sequence.view(end2-1.).unwrap().hp,80.);
 assert!(fx.sequence.view(end2).is_none());
 fx.defer_until_frame(0.);assert!(fx.presentation_pending(10000.));
 fx.begin_frame(10000.);assert_eq!(fx.sequence.view(10000.).unwrap().hp,100.);
 assert_eq!(fx.sequence.view(10000.+end1).unwrap().hp,80.);
 fx.clear();assert!(!fx.presentation_pending(0.));
}
#[test]
fn sequencing_observer_does_not_change_simulation_and_reports_cost() {
 let mut r=room();r.player.abilities.clear();
 for i in 0..20 {let mut a=corpse_core::population::create_actor_revision("rat",200.+i as f64,20.+(i%10) as f64,12.+(i/10) as f64,false,52.).unwrap();a.hp=100.;r.actors_at_mut(r.depth).push(a);}
 let mut expected=r.clone();let t=std::time::Instant::now();corpse_core::engine::dispatch(&mut expected,&Command::Wait).unwrap();let plain=t.elapsed();
 let mut engine=temporal::Engine::new(r).unwrap();let mut fx=effects::Effects::default();let t=std::time::Instant::now();dispatch(&mut engine,&mut fx,0.,&Command::Wait).unwrap();
 eprintln!("dense room: core {:?}; observed {:?}",plain,t.elapsed());
 assert_eq!(engine.run.player.hp,expected.player.hp);assert_eq!(engine.run.rng,expected.rng);assert_eq!(engine.run.tick,expected.tick);
 assert_eq!(serde_json::to_value(&engine.run.actors).unwrap(),serde_json::to_value(&expected.actors).unwrap());
}

#[test]
fn death_swift_corpse_is_visible_before_nova_and_input_stays_blocked() {
    for heartless in [true, false] {
        let mut run = room();
        run.player.abilities = vec!["grisha-death-swift".into()];
        run.player.stats.accuracy = 10000.;
        let depth = run.depth;
        let victim = &mut run.actors_at_mut(depth)[0];
        victim.x = 11.; victim.y = 10.; victim.hp = 1.;
        victim.conditions.clear(); victim.abilities.clear(); victim.heartless = heartless.into();
        let before = run.clone();
        let observer = corpse_core::events::PresentationObserver::install(|r| std::rc::Rc::new(r.clone()));
        let out = corpse_core::engine::dispatch(&mut run, &Command::Move { dx: 1., dy: 0. }).unwrap();
        let frames = observer.take();
        let mut fx = effects::Effects::default();
        fx.add(out.events, run.tick, run.depth, 0., false);
        fx.sequence.capture_run(before, frames, &fx.cues, crate::appearance_profile::Profile::defaults());
        let nova = fx.cues.iter().find(|c| c.event.animation.as_ref().is_some_and(|a| a.proposal == "P52")).unwrap();
        let start = nova.started;
        let end = start + effects::duration(&nova.event);
        assert!(!fx.cues.iter().any(|c| c.event.animation.as_ref().is_some_and(|a| a.stage == Stage::Death)));
        let view = fx.sequence.view(start).expect("nova must hold a detached view");
        if heartless {
            assert!(view.cells.iter().any(|c| c.x == 11 && c.y == 10 && c.corpse));
        } else {
            // Ordinary hearts draw above corpses; the ground inspector still records
            // the dead actor, and the living monster row must already be gone.
            assert!(view.ground_entities.iter().any(|g| g.x == 11 && g.y == 10 && matches!(g.kind, crate::render::enemy_list::GroundKind::Corpse)));
            assert!(view.cells.iter().any(|c| c.x == 11 && c.y == 10 && c.label.contains("<heart>")));
        }
        assert!(!view.creatures.iter().any(|c| c.id == 123.));
        assert!(fx.presentation_pending(start));
        assert!(fx.presentation_pending(end - 1.));
        let serialized = serde_json::to_vec(&run).unwrap();
        let mut painter = Painter::new();
        painter.game_at(view, "", false, 0.);
        let corpse_pixels = painter.pixels.clone();
        painter.effects(view, &fx.cues, start + (end-start)*0.4, false);
        assert_ne!(painter.pixels, corpse_pixels, "nova must render over the already-dead scene");
        capture(&painter, "death-swift-corpse-before-nova");
        assert_eq!(serialized, serde_json::to_vec(&run).unwrap(), "painting must never spend another turn");
    }
    }

#[test]
    fn i_came_telepathy_is_not_presented_until_thread_finishes() {
        let mut run=room();
        run.player.conditions.clear();
        run.player.stats.perception=0.;
        run.player.abilities=vec!["pelian-i-came-for-you".into()];
        corpse_core::revision50_ability_energy::initialize_reserve(&mut run.player,"pelian-i-came-for-you",10.,10.).unwrap();
        run.floor_mut().unwrap().lights.fill(0.);
        let d=run.depth;
        run.actors_at_mut(d)[0].x=35.;
        run.actors_at_mut(d)[0].state="sleeping".into();
        let before=run.clone();
        assert!(!corpse_core::vision::visible_actor(&before,&before.actors_at(d)[0]));
        let observer=corpse_core::events::PresentationObserver::install(|r|std::rc::Rc::new(r.clone()));
        let out=corpse_core::engine::dispatch(&mut run,&Command::Ability{id:"pelian-i-came-for-you".into(),target:123.0.into(),x:35.0.into(),y:10.0.into()}).unwrap();
        let frames=observer.take();
        assert!(corpse_core::vision::telepathic(&run,&run.actors_at(d)[0]));
        let mut fx=effects::Effects::default();fx.add(out.events,run.tick,run.depth,0.,false);
        fx.sequence.capture_run(before,frames,&fx.cues,crate::appearance_profile::Profile::defaults());
        let line=fx.cues.iter().find(|c|c.event.animation.as_ref().is_some_and(|a|a.proposal=="P08"&&a.style=="thread-grow")).unwrap();
        let end=line.started+effects::duration(&line.event);
        for time in [line.started,(line.started+end)/2.,end-1.] {
            let view=fx.sequence.view(time).unwrap();
            assert!(!view.creatures.iter().any(|c|c.id==123.),"telepathic identity revealed before line finished at {time}");
            assert!(fx.presentation_pending(time));
        }
        let final_view=observe::observe(&run);
        assert!(final_view.creatures.iter().any(|c|c.id==123.));
    }


#[test]
fn potion_wave_actual_telepathy_and_review_fixtures(){
 for effect in ["telepathy","incineration","darkness","shattering"] {
  let mut run=room();run.potion_rules_from=0usize.into();run.player.conditions.clear();run.player.stats.perception=0.;run.player.abilities.clear();run.floor_mut().unwrap().lights.fill(0.);
  let d=run.depth;run.actors_at_mut(d)[0].x=35.;run.actors_at_mut(d)[0].state="sleeping".into();
  if effect=="shattering" {let f=run.floor_mut().unwrap();let w=f.width();for x in 11..=16 {f.tiles[12*w+x]="wall".into();}}
  run.inventory.push(corpse_core::Item{id:900.,kind:"potion".into(),name:format!("Potion of {effect}"),glyph:"!".into(),effect:effect.to_string().into(),..Default::default()});
  let before=run.clone();let observer=corpse_core::events::PresentationObserver::install(|r|std::rc::Rc::new(r.clone()));
  let events=corpse_core::engine::dispatch(&mut run,&Command::Use{id:900.}).unwrap().events;let frames=observer.take();
  let serialized=serde_json::to_vec(&run).unwrap();
  let export_frames:Vec<_>=frames.iter().map(|f|serde_json::json!({"action":f.action,"run":f.observation.downcast_ref::<Run>().unwrap()})).collect();
  if let Ok(dir)=std::env::var("CORPSE_POTION_EXPORT_DIR"){std::fs::create_dir_all(&dir).unwrap();std::fs::write(format!("{dir}/{effect}.json"),serde_json::to_vec(&serde_json::json!({"before":before,"after":run,"events":events,"frames":export_frames})).unwrap()).unwrap();}
  let mut fx=effects::Effects::default();fx.add(events,run.tick,run.depth,0.,false);fx.sequence.capture_run(before,frames,&fx.cues,crate::appearance_profile::Profile::defaults());
  assert!(fx.presentation_pending(0.));
  if effect=="telepathy" {
   let cue=fx.cues.iter().find(|c|c.event.animation.as_ref().is_some_and(|a|a.style=="wave-reveal-telepathy")).unwrap();
   let max=cue.event.animation.as_ref().unwrap().cells.iter().map(|p|((p.x-10.).powi(2)+(p.y-10.).powi(2)).sqrt()).fold(1f64,f64::max);
   let arrival=cue.started+(25./max*10.-1e-9).ceil()*65.;
   assert!(!fx.sequence.view(arrival-0.01).unwrap().creatures.iter().any(|c|c.id==123.));
   assert!(fx.sequence.view(arrival).unwrap().creatures.iter().any(|c|c.id==123.));
   assert!(corpse_core::vision::telepathic(&run,&run.actors_at(d)[0]));
  }
  assert_eq!(serialized,serde_json::to_vec(&run).unwrap());
 }
}

#[test] fn checklist_highlights_never_schedule_or_extend_real_animations() {
 let styles=["collapse","gear","eye","shield","droplet","slash","puncture","speed","fold","unfold","wave-ichor","crystal","slab","wave-pressure","arc-redirect","droplet-return"];
 for (reduced,instant) in [(false,false),(true,false),(false,true)] {
  let mut fx=effects::Effects::default();fx.configure_motion(reduced,instant);
  let flashes=styles.iter().enumerate().map(|(i,s)|event("E70",s,Stage::Special,i as u32,&[(2.,3.),(4.,3.)])).collect();
  fx.add(flashes,1.,1.,0.,false);fx.defer_until_frame(0.);
  assert!(fx.cues.is_empty());assert!(!fx.presentation_pending(0.));assert!(!fx.travel_pending(0.));assert!(!fx.animate(0.));
  fx.begin_frame(10.);assert!(!fx.presentation_pending(10.));
 }
 for style in ["line-grow","line-hold","thread-grow","nova-pink-small","box-contract","wave-reveal-blue","map-reveal","moving-actor","light100"] {
  assert!(effects::admitted(&event("P23",style,Stage::Special,0,&[(2.,3.)])),"one visible cell still belongs to {style}");
  let real=event("P23",style,Stage::Special,0,&[(2.,3.),(3.,3.)]);let mut baseline=effects::Effects::default();baseline.add(vec![real.clone()],1.,1.,0.,false);
  let mut fx=effects::Effects::default();fx.add(vec![real,event("E70","collapse",Stage::Death,0,&[(2.,3.)]),event("shared","ripple",Stage::Special,1,&[(3.,3.)])],1.,1.,0.,false);
  assert_eq!(fx.cues.len(),1,"{style}");assert_eq!(fx.cues[0].event,baseline.cues[0].event);assert_eq!(fx.cues[0].started,baseline.cues[0].started);
  for t in [0.,100.,500.,1200.] {assert_eq!(fx.presentation_pending(t),baseline.presentation_pending(t),"{style}");}
 }
 // Both ordinary terminal and creature death flashes are gone, not the Space gate.
 for kind in ["animation","cosmetic-death"] {let mut death=event("E70","collapse",Stage::Death,0,&[(2.,3.)]);death.kind=kind.into();let mut fx=effects::Effects::default();fx.add(vec![death],1.,1.,0.,false);assert!(fx.cues.is_empty());}
}

#[test] fn checklist_exceptions_preserve_ui_explosions_and_projectiles() {
 let mut receipts=vec![event("P57","burst-ember",Stage::Special,0,&[(2.,3.)]),event("E37","burst-ember",Stage::Special,1,&[(2.,3.)]),event("A01","bolt",Stage::Travel,2,&[(2.,3.),(3.,3.)]),event("shared","bolt",Stage::Travel,3,&[(2.,3.),(3.,3.)])];
 let mut hud=event("A01","energy-drain",Stage::Special,4,&[]);hud.animation.as_mut().unwrap().surface=Some("inventory".into());receipts.push(hud);
 let mut fx=effects::Effects::default();fx.add(receipts,1.,1.,0.,false);assert_eq!(fx.cues.len(),5);assert_eq!(effects::inventory_marks(&fx.cues,fx.cues[4].started+20.).len(),1);
 for cue in &fx.cues[..4] {assert!(!effects::tiles(cue,cue.started,false).is_empty());}
}

#[test]
fn bombardier_nova_moves_outward_yellow_to_orange_and_respects_the_receipt() {
    let cells=[(10.,10.),(11.,10.),(15.,10.)];
    let mut blast=event("E37","nova-bombardier",Stage::Special,0,&cells);
    blast.to=EventPoint{x:10.,y:10.};
    assert!(effects::admitted(&blast));
    let mut fx=effects::Effects::default();
    fx.add(vec![blast],1.,1.,0.,false);
    let cue=&fx.cues[0];
    let at=|ms| effects::tiles(cue,cue.started+ms,false);
    let center=at(0.);
    assert_eq!(center.len(),1);
    assert_eq!(center[0].color,[255,236,68]);
    assert_eq!((center[0].x,center[0].y),(10,10));
    let nearer=at(130.);
    assert!(nearer.iter().any(|t|t.x==10&&t.color[1]<160));
    assert!(nearer.iter().any(|t|t.x==11));
    assert!(!nearer.iter().any(|t|t.x==15));
    let farther=at(315.);
    assert_eq!(farther.len(),1);
    assert_eq!((farther[0].x,farther[0].y),(15,10));
    assert_eq!(farther[0].color,[255,236,68]);
    assert!(at(510.).is_empty());
    let reduced=effects::tiles(cue,cue.started,true);
    assert_eq!(reduced.len(),3);
    assert!(reduced.iter().all(|t|t.light<0.3));
}

#[test] fn checklist_legacy_projectile_requires_an_actual_route() {
 let mut e=event("shared","bolt",Stage::Travel,0,&[(2.,3.)]);e.animation=None;e.kind="projectile".into();
 assert!(!effects::admitted(&e));e.from=Some(EventPoint{x:1.,y:3.});assert!(effects::admitted(&e));
 e.kind="burst".into();e.glyph=Some("人".into());assert!(effects::admitted(&e));
}

#[test]
fn enemy_fire_breath_reveals_grass_fire_after_the_beam_head_departure() {
    for kind in ["dragon","hemogoblin-mech"] {
        let mut r=crate::staged_firebolt::tests::room();
        r.inventory.clear();
        r.player.x=16.;
        r.player.hp=5000.;r.player.max_hp=5000.;r.player.base_max_hp=5000.0.into();
        let mut a=corpse_core::population::create_actor_revision(kind,901.,11.,10.,false,52.).unwrap();
        a.state="hunting".into();a.stats.perception=300.;a.energy=50.;
        if kind=="hemogoblin-mech" {
            let pilot=corpse_core::population::create_actor_revision("hemogoblin-inventor",902.,11.,10.,false,52.).unwrap();
            a.monster_state.get_or_insert_with(Default::default).pilot=Box::new(pilot).into();
        }
        r.actors_at_mut(r.depth).push(a);
        let f=r.floor_mut().unwrap();let w=f.width();
        for x in [12,14,15] { f.tiles[10*w+x]="grass".into(); }
        let mut engine=temporal::Engine::new(r).unwrap();
        let mut fx=effects::Effects::default();
        assert!(crate::dispatch(&mut engine,&mut fx,100.,&Command::Wait).unwrap().took_turn);
        let travel=fx.cues.iter().find(|cue|cue.event.animation.as_ref().is_some_and(|a|a.proposal=="E03"))
            .unwrap_or_else(||panic!("actual {kind} turn did not breathe: {:?}",engine.run.log));
        let cue=travel.event.animation.as_ref().unwrap();
        assert_eq!((cue.delivery,cue.stage),(Delivery::Magic,Stage::Travel));
        assert_eq!(cue.arrival_steps.as_ref().unwrap().len(),cue.cells.len());
        let departure=|x:f64| {
            let index=cue.cells.iter().position(|p|p.x==x&&p.y==10.).unwrap();
            travel.started+effects::departure_ms(&travel.event,index)
        };
        let near=departure(12.);let far=departure(15.);
        assert!(near<far);
        let fire=|view:&View,x|view.cells.iter().any(|c|c.x==x&&c.y==10&&c.fire);
        assert!(!fire(fx.sequence.view(near-1.).unwrap(),12));
        let middle=fx.sequence.view(near).unwrap();
        assert!(fire(middle,12));assert!(!fire(middle,15));
        assert!(fire(fx.sequence.view(far).unwrap(),15));
        let mut painter=Painter::new();
        let saved=engine.save().unwrap();
        painter.game_at(middle,"",false,near);
        painter.effects(middle,&fx.cues,near,false);
        assert_eq!(engine.save().unwrap(),saved,"presentation must not change gameplay");
    }
}

#[test]
fn enemy_gasser_scream_only_marks_the_paid_exhalation() {
    for (kind,ready) in [("pale:Breather",true),("pale:Greater Breather",true),("pale:Breather",false)] {
        let mut r=crate::staged_firebolt::tests::room();
        let mut a=corpse_core::population::create_actor_revision(kind,901.,13.,10.,false,52.).unwrap();
        a.state="hunting".into();a.stats.perception=300.;a.energy=if ready{50.}else{0.};
        if !ready {a.conditions.insert("paralyzed".into(),6.);}
        r.actors_at_mut(r.depth).push(a);
        let mut engine=temporal::Engine::new(r).unwrap();
        let mut fx=effects::Effects::default();
        assert!(crate::dispatch(&mut engine,&mut fx,100.,&Command::Wait).unwrap().took_turn);
        let waves:Vec<_>=fx.cues.iter().filter(|c|c.event.animation.as_ref().is_some_and(|a|a.proposal=="E57")).collect();
        assert_eq!(waves.len(),usize::from(ready),"{kind}: {:?}",engine.run.log);
        if let Some(wave)=waves.first(){
            assert_eq!(wave.event.animation.as_ref().unwrap().style,"wave-gasser");
            assert_eq!(effects::tiles(wave,wave.started,false).len(),1);
            assert!(effects::tiles(wave,wave.started+80.,false).len()>1);
        }
        assert!(fx.cues.iter().all(|c|!c.event.animation.as_ref().is_some_and(|a|a.proposal=="E56")));
    }
}

fn placed_bulwark() -> (corpse_core::Run, corpse_core::Run, effects::Effects) {
    let mut before=room();
    let id=corpse_core::abilities::BULWARK;
    before.player.abilities=vec![id.into()];
    before.player.ability_reserves=Field::Missing;
    before.player.energy=50.;
    corpse_core::revision50_ability_energy::initialize_reserve(&mut before.player,id,10.,0.).unwrap();
    let mut engine=crate::temporal::Engine::new(before.clone()).unwrap();
    let mut fx=effects::Effects::default();
    let out=crate::dispatch(&mut engine,&mut fx,500.,&Command::Ability{
        id:id.into(),target:Field::Missing,x:16.0.into(),y:11.0.into(),
    }).unwrap();
    assert!(!out.took_turn);
    assert_eq!(engine.run.tick,before.tick);
    assert_eq!(engine.run.player.energy,30.);
    fx.begin_frame(500.);
    (before,engine.run.clone(),fx)
}

#[test]
fn bulwark_cast_paints_the_glyph_before_the_nonblocking_green_nova() {
    use corpse_core::animation_shapes::BULWARK_NOVA;
    let (before,after,fx)=placed_bulwark();
    let cue=fx.cues.iter().find(|c|c.event.animation.as_ref().is_some_and(|a|a.style==BULWARK_NOVA)).unwrap();
    assert_eq!(cue.event.to,EventPoint{x:16.,y:11.});
    assert_eq!(cue.event.color.as_deref(),Some("#56ff37"));
    assert!(effects::tiles(cue,550.,false).is_empty());
    let wave=effects::tiles(cue,800.,false);
    assert!(wave.len()>1 && wave.iter().all(|t|(t.x,t.y)!=(16,11) && t.color==[86,255,55]));
    assert!(effects::tiles(cue,1200.,false).is_empty());
    assert!(!fx.presentation_pending(500.) && !fx.presentation_pending(800.));
    assert!(fx.sequence.view(550.).is_none(),"the live ward must be the base scene");
    let pre=observe::observe(&before);let post=observe::observe(&after);
    let has_ward=|v:&View|v.cells.iter().any(|c|(c.x,c.y)==(16,11) && c.animations.iter().any(|a|matches!(a,render::Animation::WardPulse{..})));
    assert!(!has_ward(&pre) && has_ward(&post));
    let mut p=Painter::new();p.resize(1280,800);p.set_responsive_canvas(true);
    let (cw,ch,ox,oy)=p.map_layout(post.width,post.height);
    let patch=|p:&Painter| {
        let x=(ox+16*cw) as usize;let y=(oy+11*ch) as usize;
        (y..y+ch as usize).flat_map(|row|p.pixels[(row*p.width+x)*4..(row*p.width+x+cw as usize)*4].iter().copied())
            .collect::<Vec<_>>()
    };
    p.game_at(&post,"",false,1200.);let bright=patch(&p);
    p.game_at(&post,"",false,1800.);let dim=patch(&p);
    let green=|r:&[u8]|r.chunks_exact(4).map(|c|u64::from(c[1])).sum::<u64>();
    assert!(green(&bright)>green(&dim),"ward's green ink dims between peaks");
    p.game_at(&post,"",false,1200.);assert_eq!(patch(&p),bright,"pulse is deterministic");
    let snapshot=post.terrain_snapshot.as_ref().unwrap();
    let (rebuilt,_,_)=observe::terrain_frame(snapshot,&p.profile,0,1200.);
    assert!(rebuilt.iter().any(|c|(c.x,c.y)==(16,11) && c.animations.iter().any(|a|matches!(a,render::Animation::WardPulse{..}))));
}

#[test]
#[ignore = "explicit review capture; native painter and FFmpeg"]
fn capture_bulwark_green_nova() {
    use std::{io::Write, process::{Command as Process,Stdio}};
    let output=std::env::var("CORPSE_BULWARK_VIDEO").expect("output path");
    let (before,after,fx)=placed_bulwark();
    let mut p=Painter::new();p.resize(1280,800);p.set_responsive_canvas(true);
    let pre=observe::observe_with_profile(&before,&p.profile);
    let post=observe::observe_with_profile(&after,&p.profile);
    let (cw,ch,ox,oy)=p.map_layout(post.width,post.height);
    let crop=format!("crop={}:{}:{}:{},scale=760:-2:flags=neighbor",cw*13,ch*9,ox+8*cw,oy+7*ch);
    let mut encoder=Process::new("ffmpeg").args(["-hide_banner","-loglevel","error","-y",
        "-f","rawvideo","-pix_fmt","rgba","-s","1280x800","-r","30","-i","-",
        "-vf",&crop,"-an","-c:v","libx264","-threads","2","-crf","17","-pix_fmt","yuv420p",
        "-movflags","+faststart",&output]).stdin(Stdio::piped()).spawn().unwrap();
    let mut sink=encoder.stdin.take().unwrap();
    for frame in 0..96 {
        let now=frame as f64*1000./30.;
        let view=if now<500. {&pre} else {fx.sequence.view(now).unwrap_or(&post)};
        p.game_at(view,"",false,now);
        p.effects(view,&fx.cues,now,false);
        sink.write_all(&p.pixels).unwrap();
    }
    drop(sink);assert!(encoder.wait().unwrap().success());
}

#[test]
fn commandment_slide_precedes_the_enemys_same_turn_return_without_tile_light() {
    let mut r=room();
    let id=corpse_core::revision50_combat::COMMANDMENT;
    r.player.abilities=vec![id.into()];
    r.player.active=vec![id.into()];
    r.player.ability_reserves=Field::Missing;
    corpse_core::revision50_ability_energy::initialize_reserve(&mut r.player,id,10.,10.).unwrap();
    r.player.stats.accuracy=1000.;
    r.player.stats.offense=0.;
    let victim=&mut r.actors_at_mut(r.depth)[0];
    victim.x=11.;
    victim.state="hunting".into();
    victim.hp=500.;
    victim.max_hp=500.;
    victim.stats.perception=100.;
    let width=r.floor().unwrap().width();
    r.floor_mut().unwrap().tiles[10*width+13]="wall".into();
    let before=r.clone();
    let mut engine=temporal::Engine::new(r).unwrap();
    let mut fx=effects::Effects::default();
    dispatch(&mut engine,&mut fx,0.,&Command::Move{dx:1.,dy:0.}).unwrap();
    let cue=fx.cues.iter().find(|c|c.event.animation.as_ref().is_some_and(|a|
        a.style==corpse_core::events::COMMANDMENT_SLIDE)).unwrap_or_else(||panic!("no slide: player=({},{}) energy={} rat={:?} logs={:?}",engine.run.player.x,engine.run.player.y,engine.run.player.energy,corpse_core::engine::actor(&engine.run,123.).map(|a|(a.x,a.y,a.hp,a.state.as_str())),engine.run.log));
    let animation=cue.event.animation.as_ref().unwrap();
    assert_eq!(animation.hide_actor,Some(123.));
    assert_eq!(animation.cells.iter().map(|p|p.x).collect::<Vec<_>>(),[11.,12.]);
    assert_eq!(corpse_core::engine::actor(&engine.run,123.).unwrap().x,11.,"enemy already moved back in the simulation");
    assert!(!fx.cues.iter().any(|c|c.event.animation.as_ref().is_some_and(|a|
        a.proposal=="shared" && matches!(a.style.as_str(),"slash"|"puncture"|"miss"))));
    let mut painter=Painter::new();
    painter.set_responsive_canvas(true);
    for (age, expected, name) in [(0.,11.,"origin"),(90.,11.5,"middle"),(220.,12.,"held-away")] {
        let time=cue.started+age;
        let frame=fx.sequence.view(time).expect("the result is held for the push");
        assert!(!frame.cells.iter().any(|c|c.actor_id==Some(123.)));
        assert!(frame.cells.iter().any(|c|c.x==11&&c.y==10&&c.actor_id.is_none()));
        assert_eq!(crate::divine_animation_shapes::commandment_pose(&cue.event,age),Some((expected,10.)));
        assert!(effects::tiles(cue,time,false).is_empty());
        painter.game_at(frame,"",false,0.);
        let unpainted=crc32fast::hash(&painter.pixels);
        painter.effects(frame,&fx.cues,time,false);
        assert_ne!(crc32fast::hash(&painter.pixels),unpainted,"a single moving glyph is painted");
        capture(&painter,&format!("commandment-{name}"));
    }
    assert!(fx.sequence.view(cue.started+effects::duration(&cue.event)).is_none());
    let after=observe::observe(&engine.run);
    assert!(after.cells.iter().any(|c|c.actor_id==Some(123.) && c.x==11));
    let mut reduced=effects::Effects::default();
    reduced.configure_motion(true,false);
    reduced.add(vec![cue.event.clone()],before.tick,before.depth,0.,false);
    assert!(reduced.cues.is_empty()&&!reduced.presentation_pending(0.));
}

#[test]
fn unseen_floor_rewind_fades_between_the_actual_gameplay_scenes() {
    for lethal in [false,true] {
        let mut r=room();
        let id=corpse_core::future_floor::ID;
        r.player.abilities=vec![id.into()];
        r.future_floor_rules_from=0usize.into();
        r.future_floor=None;
        corpse_core::future_floor::capture_entry(&mut r).unwrap();
        let mut engine=temporal::Engine::new(r).unwrap();
        engine.dispatch(&Command::Move{dx:0.,dy:1.}).unwrap();
        assert_eq!(engine.run.player.y,11.);
        let command=Command::Ability{id:id.into(),target:Field::Missing,x:Field::Missing,y:Field::Missing};
        let mut fx=effects::Effects::default();
        let action=if lethal {
            engine.run.player.hp=1.;
            engine.run.player.conditions.insert("poisoned".into(),5.);
            &Command::Wait
        } else {&command};
        let out=dispatch(&mut engine,&mut fx,10.,action).unwrap();
        assert!(out.changed);
        assert_eq!(engine.run.player.y,10.);
        assert!(corpse_core::future_floor::used(&engine.run,engine.run.depth));
        assert_eq!(fx.cues.len(),1,"the fade replaces the old nova");
        fx.begin_frame(200.);
        let midpoint=200.+effects::REWIND_MIDPOINT_MS;
        let avatar=|t:f64| {
            let view=fx.sequence.view(t).unwrap();
            view.cells.iter().rev().find(|c|c.actor_id==Some(view.player_id)).unwrap().y
        };
        assert_eq!(avatar(midpoint-1.),11);
        assert_eq!(avatar(midpoint),10);
        assert_eq!(avatar(midpoint+1.),10);
        let (color,alpha)=effects::rewind_tint(&fx.cues,midpoint).unwrap();
        assert_eq!(alpha,255);
        assert_eq!(effects::rewind_tint(&fx.cues,375.).unwrap().1,128);
        assert_eq!(effects::rewind_tint(&fx.cues,725.).unwrap().1,128);
        assert!(effects::tiles(&fx.cues[0],midpoint,false).is_empty());
        let mut painter=Painter::new();
        painter.game_at(fx.sequence.view(midpoint).unwrap(),"",false,0.);
        painter.ending_fade(color,alpha);
        assert!(painter.pixels.chunks_exact(4).all(|p| p[..3]==color));
        assert!(fx.sequence.view(900.).is_none());
        assert!(effects::rewind_tint(&fx.cues,900.).is_none());
        for instant in [false,true] {
            let mut reduced=effects::Effects::default();
            reduced.configure_motion(true,instant);
            reduced.add(vec![fx.cues[0].event.clone()],0.,engine.run.depth,0.,true);
            assert!(!reduced.presentation_pending(0.) && reduced.cues.is_empty());
        }
        // No animation on a second attempt on the same floor.
        let out=dispatch(&mut engine,&mut fx,1000.,&command).unwrap();
        assert!(!out.changed);
        assert!(fx.cues.is_empty());
    }
}

#[test]
fn adjacent_hidden_attacker_appears_in_the_desktop_view_for_one_turn() {
    let mut r=room();
    r.player.conditions.clear();
    r.player.abilities.clear();
    let victim=r.player.clone();
    let rat=&mut r.actors_at_mut(r.depth)[0];
    rat.x=11.;
    rat.y=10.;
    rat.state="hunting".into();
    rat.stats.perception=100.;
    rat.last_seen=corpse_core::ActorLastSeen{x:victim.x,y:victim.y}.into();
    rat.conditions.insert("invisible".into(),100.);
    let mut engine=temporal::Engine::new(r).unwrap();
    let visible=|r:&Run|crate::observe::observe(r).cells.iter().any(|c|c.actor_id==Some(123.));
    assert!(!visible(&engine.run));
    engine.dispatch(&Command::Wait).unwrap();
    assert!(visible(&engine.run),"the admitted adjacent attack reveals the previously invisible rat");
    let depth=engine.run.depth;
    engine.run.actors_at_mut(depth)[0].conditions.insert("paralyzed".into(),4.);
    engine.dispatch(&Command::Wait).unwrap();
    assert!(!visible(&engine.run),"without another attack the reveal expires");
}
