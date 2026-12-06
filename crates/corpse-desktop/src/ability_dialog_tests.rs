use super::*;
fn source_row(p:&Painter) -> (Rect,DetailAnchor) {
    let row=p.game_ability_rect(6);
    (row,DetailAnchor::Ability(row))
}
fn ability(description: &str) -> AbilityView {
    AbilityView { reserve:None,indicator:None,fortunes:None,pending_reserve_loss:0., id: "test".into(), name: "Observe".into(), description: description.into(),
        color: super::super::GOLD, cost: "10 Energy".into(), state: "Ready".into(),
        active: false, mode: "Active".into(), supported: true }
}
fn capture(name: &str, p: &Painter) {
    if let Ok(dir) = std::env::var("CORPSE_ABILITY_DIALOG_OUTPUT") {
        std::fs::create_dir_all(&dir).unwrap();
        let file = std::fs::File::create(format!("{dir}/{name}.png")).unwrap();
        let mut enc = png::Encoder::new(file, p.width as u32, p.height as u32);
        enc.set_color(png::ColorType::Rgba); enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&p.pixels).unwrap();
    }
}
#[test]
fn ability_dialog_fits_content_and_touches_ability_rail_at_every_resolution() {
    let short = ability("See nearby creatures.");
    let long = ability(&format!("FIRST. {} FINAL.", "A complete description remains available by scrolling. ".repeat(80)));
    let mut p = Painter::new();
    for (w,h) in [(1280,800),(1920,1080),(1537,911),(960,1200),(960,720)] {
        p.resize(w,h); p.set_responsive_canvas(true);
        let (row,anchor)=source_row(&p);
        for a in [&short, &long] {
            let layout = Layout::resolve(&p,a,anchor);
            let b = bounds(&p,a,anchor).unwrap();
            assert!((b.right() as i32-p.native_x(p.hud_tracks().divine.0 as f64)).abs()<=2);
            if std::ptr::eq(a,&short) {
                assert_eq!(b.y,p.native_y(row.1 as f64) as usize);
            } else {
                assert_eq!(b.y,p.native_y(p.hud_tracks().divine.1 as f64) as usize,
                    "very tall panels move above the clicked row, clamped to the rail ceiling");
            }
            assert!(b.bottom()<=p.height);
            let prior = (p.scale,p.origin,p.responsive_canvas,p.clip);
            p.clear([1,2,3]); p.ability_detail(a,usize::MAX, anchor);
            assert_eq!((p.scale,p.origin,p.responsive_canvas,p.clip),prior);
            for (i,pixel) in p.pixels.chunks_exact(4).enumerate() {
                if !b.contains(i%p.width,i/p.width) { assert_eq!(&pixel[..3],&[1,2,3],"outside exact dialog bounds"); }
            }
            if a.id == short.id && a.description == short.description {
                assert!(!layout.scrolling);
                assert_eq!(layout.height,layout.lines.iter().map(|l|l.height+l.gap).sum::<i32>()+2*PAD+FOOTER);
                assert!(layout.height < 200,"short prose must not retain the old 500-pixel box");
                assert!(layout.width < 516,"short prose shrinks horizontally too");
            } else {
                assert!(layout.scrolling);
                assert!(layout.first(usize::MAX)>0);
                let first=layout.first(usize::MAX);
                let visible_height=layout.lines.iter().skip(first).enumerate().map(|(i,l)|l.height+if i==0{0}else{l.gap}).sum::<i32>();
                assert!(visible_height<=layout.body_height,"last line remains accessible");
            }
        }
    }
}
#[test]
fn ability_dialog_wraps_headers_and_restores_after_resize_scroll_and_dismissal() {
    let run:corpse_core::Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
    let before=run.clone(); let view=crate::observe::observe(&run);
    let short=ability("See nearby creatures.");
    let mut long=ability(&format!("FIRST. {} FINAL.","No authored ability content is lost. ".repeat(100)));
    long.name="A very long observed ability name that wraps instead of being truncated".into();
    long.cost="Reserve 50/50 · 15 NRG + action".into();
    let mut p=Painter::new(); let mut full=Painter::new();
    for (w,h) in [(1280,800),(1537,911),(960,1200)] {
        for p in [&mut p,&mut full] {p.resize(w,h);p.set_responsive_canvas(true);}
        let (_,anchor)=source_row(&p);
        let mut plan=crate::render::tile_damage::TilePlanner::default();
        let mut tracker=crate::tile_overlay::Tracker::default();
        plan.replace_view(None,&view,&p);
        let mut clear=None;
        for (step,show) in [None,Some((&short,0)),Some((&long,0)),Some((&long,usize::MAX)),None,Some((&short,0)),None].into_iter().enumerate() {
            let state=crate::tile_overlay::Frame {panels: show.and_then(|(a,_)|p.ability_detail_damage(a, anchor)).into_iter().collect(),redraw_panels:true,..Default::default()};
            for rect in tracker.changes(&p,&state) { plan.mark_native_rect(rect); }
            crate::tile_overlay::finish_dependencies(&mut p,&mut plan,&state);
            plan.paint_base(&mut p,&view,"Inspect: a remembered floor.",0.);
            if !p.tile_mask.is_empty() { if let Some((a,offset))=show {p.ability_detail(a,offset, anchor);} }
            p.tile_clip_enabled=false;
            full.game_at(&view,"Inspect: a remembered floor.",false,0.);
            if let Some((a,offset))=show {full.ability_detail(a,offset, anchor);}
            assert!(p.pixels==full.pixels,"tile/full equality {w}x{h} step {step}");
            if show.is_none() { if let Some(base)=&clear {assert_eq!(&p.pixels,base);}else{clear=Some(p.pixels.clone());} }
            else {capture(&format!("ability-{w}x{h}-{step}"),&p);}
            tracker.commit(state); plan.clear_frame();
        }
    }
    assert_eq!(run,before);
}
#[test]
fn ability_dialog_respects_custom_fonts_and_preserves_all_rows() {
    let mut p=Painter::new();
    p.profile=p.profile.set("typography.tooltips.fontSize",serde_json::json!(26)).unwrap();
    p.profile=p.profile.set("typography.tooltips.lineHeight",serde_json::json!(1.8)).unwrap();
    let mut a=ability(&"Large fonts also wrap all their text. ".repeat(30));
    a.name="A full long ability name that must not vanish".into();
    a.supported=false;
    let (_,anchor)=source_row(&p);
    let l=Layout::resolve(&p,&a,anchor);
    assert!(l.scrolling);
    assert!(l.lines.iter().map(|line|line.text.as_str()).collect::<Vec<_>>().join(" ").ends_with("Native execution coverage pending"));
    assert!(l.lines.iter().all(|line|p.measure_text_role(Role::Tooltips,&line.text,line.size)<=f64::from(l.width-2*PAD)));
    let b=p.ability_detail_damage(&a, anchor).unwrap();
    assert!((b.right() as i32-p.native_x(p.hud_tracks().divine.0 as f64)).abs()<=2);
    assert_eq!(b.y,p.native_y(p.hud_tracks().divine.1 as f64) as usize);
}
#[test]
fn footer_damage_covers_text_on_wide_and_portrait_windows() {
    let run:corpse_core::Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
    let view=crate::observe::observe(&run);
    for(w,h)in[(1280,800),(1920,1080),(960,1200)] {
        let(mut p,mut full)=(Painter::new(),Painter::new());
        for p in [&mut p,&mut full]{p.resize(w,h);p.set_responsive_canvas(true);}
        let mut plan=crate::render::tile_damage::TilePlanner::default();plan.replace_view(None,&view,&p);
        let mut retained=crate::render::RetainedGame::default();
        let mut rp=Painter::new();rp.resize(w,h);rp.set_responsive_canvas(true);
        let mut empty=None;
        for text in ["","Inspect: stone floor","Select an enemy.","Inspect: floor with a heart","","Inspect: floor",""] {
            plan.mark_native_rect(p.footer_damage().unwrap());plan.finish_damage(&mut p);
            plan.paint_base(&mut p,&view,text,0.);p.tile_clip_enabled=false;
            full.game_at(&view,text,false,0.);
            retained.update(&mut rp,&view,text,0.,true,false).unwrap();
            assert!(rp.pixels==full.pixels,"retained footer {w}x{h} {text}");
            assert!(p.pixels==full.pixels,"footer updates {w}x{h} {text}");
            if text.is_empty(){if let Some(base)=&empty{assert_eq!(&p.pixels,base);}else{empty=Some(p.pixels.clone());}}
            else {assert_ne!(Some(&p.pixels),empty.as_ref());}
            plan.clear_frame();
        }
    }
}
#[test]
fn ability_dialog_authored_catalog_is_fully_wrapped_and_observation_only() {
    let mut run:corpse_core::Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
    run.simulation_revision=52.0.into(); run.offers.clear();
    run.player.abilities=["morae-see-the-future","anavani-illuminate","ursa-dream-see"].into_iter().map(str::to_owned).collect();
    run.player.active.clear();run.player.ability_reserves=corpse_core::Field::Missing;
    for id in run.player.abilities.clone(){corpse_core::revision50_ability_energy::initialize_reserve(&mut run.player,&id,50.,50.).unwrap();}
    let frozen=run.clone(); let view=crate::observe::observe(&run);
    let mut p=Painter::new(); p.set_responsive_canvas(true);
    for entry in corpse_core::progression::catalog_for_revision(52.) {
        let a=crate::ability_ui::observe(&run,&entry.id);
        let (row,anchor)=source_row(&p);
        let l=Layout::resolve(&p,&a,anchor);
        assert!(l.lines.iter().all(|line|p.measure_text_role(Role::Tooltips,&line.text,line.size)<=f64::from(l.width-2*PAD)),"{}",a.id);
        let b=p.ability_detail_damage(&a, anchor).unwrap();
        assert!((b.right() as i32-p.native_x(p.hud_tracks().divine.0 as f64)).abs()<=2,"{}",a.id);
        assert_eq!(b.y,p.native_y(row.1 as f64) as usize,"{}",a.id);
        assert!(b.bottom()<=p.height,"{}",a.id);
        if matches!(a.id.as_str(),"anavani-illuminate"|"morae-see-the-future"|"ursa-dream-see") {
            p.game_at(&view,"You see the floor and a Hemogoblin.",false,0.);
            p.ability_detail(&a,0, anchor);capture(&format!("authored-{}",a.id),&p);
        }
    }
    assert_eq!(run,frozen);
}

#[test]
fn inspection_strip_has_own_bounds_and_text_cannot_touch_border(){
    let run:corpse_core::Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
    let view=crate::observe::observe(&run);
    for(w,h)in[(1280,800),(1920,1080),(960,1200)]{
        let mut p=Painter::new();p.resize(w,h);p.set_responsive_canvas(true);
        let strip=p.hud_tracks().inspector;
        let top=strip.1;
        let bottom=strip.1+strip.3;
        assert!(p.inspection_notice_y()>top);assert!(p.inspection_notice_y()+15<bottom);
        p.game_at(&view,"",false,0.);let empty=p.pixels.clone();
        p.game_at(&view,&"Inspect: stone floor, water and a very long creature name. ".repeat(10),false,0.);
        assert_ne!(empty,p.pixels);
        for y in [top,bottom-1]{
            let y=p.native_y(y as f64)as usize;
            let start=y*p.width as usize*4;let end=start+p.width as usize*4;
            assert_eq!(&empty[start..end],&p.pixels[start..end],"text must not overwrite border");
        }
    }
}

#[test]
fn past_dream_disable_button_uses_painted_hitbox_and_is_disabled_without_anchor() {
    use super::{click, Click, Layout};
    let mut p=Painter::new();
    p.resize(1920,1080);
    p.set_responsive_canvas(true);
    let (_,anchor)=source_row(&p);
    let mut a=ability("Set an anchor or return to it.");
    a.id=corpse_core::abilities::PAST_DREAM_ID.into();
    a.name="Past Dream".into();
    let layout=Layout::resolve(&p,&a,anchor);
    let (button,enabled)=layout.disable_button().unwrap();
    assert!(!enabled);
    let b=crate::modal_ui::Rect(0,0,layout.width,layout.height);
    let (scale,(ox,oy))=p.detail_transform(b,anchor);
    let point=(ox+((button.0+button.2/2)as f64*scale).round()as i32,
               oy+((button.1+button.3/2)as f64*scale).round()as i32);
    assert_eq!(click(&p,&a,anchor,point,(1920,1080),true),Click::Keep);
    a.active=true;
    assert_eq!(click(&p,&a,anchor,point,(1920,1080),true),Click::DisablePastDream);
    assert_eq!(click(&p,&a,anchor,point,(1920,1080),false),Click::Keep);
    a.id="numo-revert".into();
    assert!(Layout::resolve(&p,&a,anchor).disable_button().is_none());
}

#[test]
fn futuresight_numbered_strip_and_full_card_render() {
    use crate::ability_ui::CustomIndicator;
    use corpse_core::future_floor::ID;
    let mut run=corpse_core::startup::create_avatar_run_rooms_first_native("futuresight-numbered-62").unwrap();
    run.player.abilities=["morae-fortune-teller",ID,"morae-all-seeing-eyes","shrail-execute","etill-riptide","ursa-sleep-walk"]
        .into_iter().map(str::to_owned).collect();
    run.offers.clear();
    let mut view=crate::observe::observe(&run);
    for (width,height) in [(1920,1080),(1280,720),(960,1200)] {
        let mut p=Painter::new();
        p.try_resize(width,height).unwrap();
        p.set_responsive_canvas(true);
        for (depth,spent) in [(1,false),(2,false),(17,true),(40,false)] {
            // Stage only the projected HUD. The backdrop is a native generated floor.
            view.depth=depth as f64;
            let mask=(1<<1)|(1<<4)|(1<<8)|(1<<11)|if spent {1<<(depth-1)}else{0};
            let a=view.abilities.iter_mut().find(|a|a.id==ID).unwrap();
            a.active= !spent;
            a.state=if spent {"Used on this floor"} else {"Ready"}.into();
            a.indicator=Some(CustomIndicator::FutureFloors{used:mask,maximum:40,current:depth});
            let a=a.clone();
            p.game_at(&view,"",false,0.);
            let i=view.abilities.iter().position(|a|a.id==ID).unwrap();
            let row=p.game_ability_rect(i);
            let anchor=DetailAnchor::Ability(row);
            let layout=Layout::resolve(&p,&a,anchor);
            assert!(!layout.scrolling);
            assert_eq!(layout.tracker.map(|(_,n,c,_)|(n,c)),Some((40,depth)));
            let b=p.ability_detail_damage(&a,anchor).unwrap();
            assert!(b.bottom()<=height);
            if width==1920 {capture(&format!("futuresight-floor-{depth}"),&p);}
            p.ability_detail(&a,0,anchor);
            if width==1920 && depth==17 { capture("futuresight-all-40", &p); }
        }
    }
}
