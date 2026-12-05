use super::*;
#[test]
fn compact_dialog_input_damage_and_canvas_restore_share_one_transform() {
    let mut p=Painter::new();
    for(w,h)in[(1280,800),(1920,1080),(1537,911),(960,1200),(960,720)] {
        p.resize(w,h);p.set_responsive_canvas(true);
        let map=crate::modal_ui::map_menu_area(p.frame().map);
        let corner=(p.native_x((map.0+map.2)as f64)as usize,p.native_y((map.1+map.3)as f64)as usize);
        let old=(p.scale,p.origin,p.logical_width(),p.logical_height());
        let sheets=[CREATURES_DOCK,HAZARD_DOCK,crate::context_detail::SHEET,
            crate::modal_ui::inspection_bounds(&p.profile)];
        let window=((w/2)as u32,(h/2)as u32);
        for b in sheets {
            let expected=p.dock_damage_rect(b).unwrap();
            assert_eq!((expected.right(),expected.bottom()),corner);
            assert!(expected.x>=p.native_x(map.0 as f64)as usize && expected.y>=p.native_y(map.1 as f64)as usize);
            let center=(b.0+b.2/2,b.1+b.3/2);
            let point=p.docked_sheet(b,|s|{
                assert_eq!(s.logical_damage_rect(b.0,b.1,b.2,b.3),Some(expected));
                let pixel=(s.native_x(center.0 as f64),s.native_y(center.1 as f64));
                ((pixel.0 as f64*window.0 as f64/w as f64).round()as i32,(pixel.1 as f64*window.1 as f64/h as f64).round()as i32)
            });
            let got=p.logical_point_for_dock(b,point.0,point.1,window);
            assert!((got.0-center.0).abs()<=3&&(got.1-center.1).abs()<=3);
            assert_eq!((p.scale,p.origin,p.logical_width(),p.logical_height()),old);
        }
    }
}
#[test]
fn compact_dialogs_render_repeatably_and_restore_background_after_dismissal() {
    let engine=corpse_core::temporal::Engine::load(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();let view=crate::observe::observe(&engine.run);let before=engine.save().unwrap();
    let mut p=Painter::new();p.set_responsive_canvas(true);p.game_at(&view,"",false,0.);let base=p.pixels.clone();
    let ability=crate::ability_ui::AbilityView{reserve:None,indicator:None,fortunes:None,pending_reserve_loss:0.,id:"test".into(),name:"A long observed ability name".into(),description:"Full ability details remain available by scrolling. ".repeat(45),color:GOLD,cost:"6 Energy".into(),state:"Ready".into(),active:false,mode:"Active".into(),supported:true};
    let ability_anchor=crate::modal_ui::DetailAnchor::Ability(p.game_ability_rect(6));
    for name in ["creatures","ability","hazard","inspection","pack","blessing"] {
        p.pixels.copy_from_slice(&base);
        match name {
            "creatures"=>p.creatures(&view,None,0),
            "ability"=>p.ability_detail(&ability,usize::MAX, ability_anchor),
            "hazard"=>p.hazard_prompt("Walk amid razorleaves? Ending your turn there costs 2% of your maximum health (rounded up)."),
            "inspection"=>{let report=crate::inspection_ui::observe_tile(&engine.run,engine.run.player.x as usize,engine.run.player.y as usize);p.docked_sheet(crate::inspection_ui::drawer_bounds(&report,&p),|p|crate::inspection_ui::paint(&report,p,0));},
            "pack"=>{let mut pack=crate::pack::PackView::observe(&engine.run);pack.configure(&p,p.frame().map.tuple());let (x,y,w,h)=pack.bounds();let map=crate::modal_ui::map_menu_area(p.frame().map);assert_eq!((x+w,y+h),(map.0+map.2,map.1+map.3));assert!(x>=map.0&&y>=map.1);pack.paint(&mut p);},
            _=>p.blessing_choices(&[ability.clone(),ability.clone(),ability.clone()],0),
        }
        assert_ne!(p.pixels,base);
        if let Ok(dir)=std::env::var("CORPSE_COMPACT_DIALOG_OUTPUT") {std::fs::create_dir_all(&dir).unwrap();let f=std::fs::File::create(format!("{dir}/{name}.png")).unwrap();let mut enc=png::Encoder::new(f,p.width as u32,p.height as u32);enc.set_color(png::ColorType::Rgba);enc.set_depth(png::BitDepth::Eight);enc.write_header().unwrap().write_image_data(&p.pixels).unwrap();}
        p.game_at(&view,"",false,0.);assert_eq!(p.pixels,base,"closing {name}");
    }
    assert_eq!(engine.save().unwrap(),before);
}


#[test]
fn transient_layouts_skip_blank_rows_and_hit_the_measured_card() {
    use crate::{ability_ui, inspection_ui, modal_ui::DetailAnchor};
    let mut p=Painter::new();
    p.resize(1920,1080);
    p.set_responsive_canvas(true);
    let run=corpse_core::startup::create_avatar_run("02-03-09:compact-panels").unwrap();
    let mut choice=ability_ui::observe(&run,"shrail-commandment");
    choice.description="Short copy.\n  \n".into();
    let short=p.blessing_layout(&[choice.clone()]);
    choice.description="Short copy.".into();
    let trimmed=p.blessing_layout(&[choice.clone()]);
    assert_eq!(short.bounds,trimmed.bounds);
    assert!(short.bounds.3 < BLESSING_MAX_HEIGHT);
    let at=(short.bounds.0+25,short.bounds.1+24);
    let pixel=p.centered_sheet(|p|(p.native_x(at.0 as f64),p.native_y(at.1 as f64)));
    let sheet=p.logical_point_for_sheet(pixel.0,pixel.1,(1920,1080));
    assert_eq!(short.hit(sheet.0,sheet.1),Some(0));
    assert_eq!(short.hit(at.0,short.bounds.1+short.bounds.3-1),None);
    choice.description="First detail.\nSecond detail.\nThird detail.".into();
    assert!(p.blessing_layout(&[choice]).bounds.3>short.bounds.3);
    let one=inspection_ui::Report{title:"Feature".into(),lines:vec!["One line.".into()],..Default::default()};
    let mut whitespace=one.clone();
    whitespace.lines=vec!["One line.".into()," ".into(),String::new()];
    assert_eq!(inspection_ui::drawer_bounds(&one,&p),inspection_ui::drawer_bounds(&whitespace,&p));
    let mut two=one.clone();
    two.lines.push("Second line.".into());
    assert!(inspection_ui::drawer_bounds(&two,&p).3>inspection_ui::drawer_bounds(&one,&p).3);
    let a=crate::context_detail::Detail::text("A god".into(),"TODO".into(),None);
    let b=crate::context_detail::Detail::text("A god".into(),"TODO\n\n".into(),None);
    assert_eq!(a.bounds(&p),b.bounds(&p));
    assert!(a.bounds(&p).3 < crate::context_detail::SHEET.3);
    assert!(a.damage(&p,DetailAnchor::Dock).is_some());
    let (hazard,rows)=p.hazard_layout("Jump?\n\n");
    assert_eq!(rows,vec!["Jump?"]);
    assert!(hazard.3<HAZARD_DOCK.3);
    let mut shutter=crate::chronicle_overlay::Shutter::default();
    shutter.open(0.,true);
    let one=crate::chronicle_overlay::bounds_painter(&p,&shutter,0.,true,1).unwrap();
    let many=crate::chronicle_overlay::bounds_painter(&p,&shutter,0.,true,20).unwrap();
    assert!(one.3<many.3);
}

#[test]
fn blessing_cards_center_on_the_drawable_and_use_eleven_for_both_text_roles() {
    use crate::typography_ui::Role;
    let run=corpse_core::startup::create_avatar_run("02-03-09:center-blessings").unwrap();
    let offers=["pelian-fated-duel","anavani-shine","ursa-oblivious"].map(|id| {
        crate::ability_ui::observe(&run,id)
    });
    assert_eq!(offers.each_ref().map(|offer| offer.name.as_str()),["Fated Duel","Shine","Oblivious"]);
    let mut p=Painter::new();
    assert_eq!(BLESSING_TEXT_SIZE,11);
    for (w,h) in [(1920,1080),(1537,911),(960,1200),(960,720)] {
        p.resize(w,h);
        p.set_responsive_canvas(true);
        if let Some(dir) = std::env::var("CORPSE_COMPACT_DIALOG_OUTPUT").ok().filter(|_| (w,h)==(1920,1080)) {
            p.game_at(&crate::observe::observe(&run),"",false,0.);
            p.blessing_choices(&offers,0);
            std::fs::create_dir_all(&dir).unwrap();
            let f=std::fs::File::create(format!("{dir}/level-up.png")).unwrap();
            let mut enc=png::Encoder::new(f,w as u32,h as u32);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(&p.pixels).unwrap();
        }
        for n in 1..=3 {
            let layout=p.blessing_layout(&offers[..n]);
            let b=layout.bounds;
            let drawn=p.sheet_damage_rect(b.0,b.1,b.2,b.3).unwrap();
            assert!((drawn.x+drawn.right()).abs_diff(w)<=2);
            assert!((drawn.y+drawn.bottom()).abs_diff(h)<=2);
            let window=((w/2) as u32,(h/2) as u32);
            for (index,(card,rows)) in layout.cards.iter().enumerate() {
                assert_eq!(rows.join(" "), offers[index].description);
                assert!(rows.iter().all(|row| p.measure_text_role(Role::Tooltips,row,11)<=f64::from(b.2-64)));
                assert!(p.measure_text_role(Role::Headings,&offers[index].name,11)<=f64::from(card.2-28));
                let native=p.centered_sheet(|p|(p.native_x((card.0+25) as f64),p.native_y((card.1+20) as f64)));
                let point=p.logical_point_for_sheet(native.0/2,native.1/2,window);
                assert_eq!(layout.hit(point.0,point.1),Some(index));
                assert_eq!(layout.hit(card.0,card.1+card.3),None);
            }
        }
    }
}
