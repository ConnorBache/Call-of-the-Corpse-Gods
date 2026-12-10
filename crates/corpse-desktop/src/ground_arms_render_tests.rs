//! Opt-in native captures and regression coverage for the wiggling floor glyph.
use super::*;
use corpse_core::{Field, Run};
use std::path::Path;

const PATCHES: [(usize,usize,isize);2]=[(13,15,1),(18,15,2)];

fn circle(cx:usize,cy:usize,r:isize)->impl Iterator<Item=(usize,usize)> {
    (-r..=r).flat_map(move |dy| (-r..=r).filter_map(move |dx| {
        (dx*dx+dy*dy<=r*r).then_some((cx.saturating_add_signed(dx),cy.saturating_add_signed(dy)))
    }))
}

fn review_scene()->Run {
    let mut r:Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
    let depth=r.depth;
    r.player.x=11.;r.player.y=14.;
    r.player.conditions.clear();
    r.player.conditions.insert("allSeeingReveal".into(),1.);
    r.player.conditions.insert("allSeeingDepth".into(),depth);
    r.actors_at_mut(depth).clear();
    r.ground_at_mut(depth).clear();
    let f=r.floor_mut().unwrap();
    f.environment=Field::Missing;f.doors=Field::Missing;f.vents=Field::Missing;
    let width=f.width();
    let mut authored=vec![String::new();f.tiles.len()];
    // A controlled common room keeps both exact shapes clear of the avatar
    // and wall glyphs. All tiles are painted by the real game renderer.
    for y in 12..=18 {
        for x in 11..=21 { f.tiles[y*width+x]="floor".into(); }
    }
    for (cx,cy,radius) in PATCHES {
        for (x,y) in circle(cx,cy,radius) {
            authored[y*width+x]="ground arms".into();
        }
    }
    f.rooms_first_terrain=authored.into();
    r
}

#[test]
fn ground_arms_nines_wiggle_in_place_and_match_retained_rendering() {
    let run=review_scene();
    let view=crate::observe::observe(&run);
    assert_eq!(PATCHES.map(|(cx,cy,r)|circle(cx,cy,r).count()),[5,13]);
    assert_eq!(view.cells.iter().filter(|c|c.label=="Ground arms").count(),18);
    for (x,y) in PATCHES.into_iter().flat_map(|(cx,cy,r)|circle(cx,cy,r)) {
        let cell=view.cells.iter().take(view.terrain_count).find(|c| c.x==x&&c.y==y).unwrap();
        assert!(cell.current&&cell.direct);
        assert_eq!(cell.glyph,"9");
        assert!(cell.animations.contains(&Animation::GroundArms));
        let report=crate::inspection_ui::observe_tile(&run,x,y);
        assert_eq!(report.title,"Ground arms");
        assert_eq!(report.scene,"Ground arms reach from the floor.");
    }
    let mut known=(*view.terrain_snapshot.as_ref().unwrap()).as_ref().clone();
    let (x,y,_)=PATCHES[0];
    let width=known.width;
    let o=&mut known.cells[y*width+x];
    o.current=false;o.direct=false;o.remembered=true;
    assert!(crate::observe::observed_floor_fixture(o).is_none());

    let (mut full,mut rect,mut tiled)=(Painter::new(),Painter::new(),Painter::new());
    let mut retained=RetainedGame::default();
    let mut plan=tile_damage::TilePlanner::default();
    plan.replace_view(None,&view,&tiled);
    let (cw,ch,ox,oy)=full.map_layout(view.width,view.height);
    let tile=full.logical_damage_rect(ox+x as i32*cw,oy+y as i32*ch,cw,ch).unwrap();
    let mut captured=Vec::new();
    for (i,now) in [0.,300.,600.,900.,1200.].into_iter().enumerate() {
        full.game_at(&view,"",false,now);
        retained.update(&mut rect,&view,"",now,i==0,i==0).unwrap();
        assert!(rect.pixels==full.pixels,"rectangle repaint at {now} ms");
        plan.mark_animation(&view,&tiled,now,false);
        plan.finish_damage(&mut tiled);
        plan.paint_base(&mut tiled,&view,"",now);
        tiled.tile_clip_enabled=false;plan.clear_frame();
        assert!(tiled.pixels==full.pixels,"tile repaint at {now} ms");
        captured.push((tile.y..tile.bottom()).flat_map(|y| {
            full.pixels[(y*full.width+tile.x)*4..(y*full.width+tile.right())*4].iter().copied()
        }).collect::<Vec<u8>>());
    }
    assert_ne!(captured[0],captured[1]);
    assert_ne!(captured[1],captured[3]);
    assert_eq!(captured[0],captured[4]);

    // Direct primitive native footprint: no paint outside an occupied cell.
    full.clear([0,0,0]);full.ground_arm_nine(100,100,12,19,[216,127,150],375.,0.4);
    let bounds=full.logical_damage_rect(100,100,12,19).unwrap();
    assert!(full.pixels.chunks_exact(4).enumerate().any(|(i,p)|
        bounds.contains(i%full.width,i/full.width) && p[..3]!=[0,0,0]));
    assert!(full.pixels.chunks_exact(4).enumerate().all(|(i,p)|
        bounds.contains(i%full.width,i/full.width) || p[..3]==[0,0,0]));
}

#[test]
#[ignore = "explicit native Ground Arms animation capture; set COTCG_GROUND_ARMS_EXPORT_DIR"]
fn export_ground_arms_native_preview() {
    let dir=std::env::var("COTCG_GROUND_ARMS_EXPORT_DIR").expect("output directory");
    let dir=Path::new(&dir);
    std::fs::create_dir_all(dir).unwrap();
    let r=review_scene();
    let mut p=Painter::new();
    p.resize(1920,1080);p.set_responsive_canvas(true);
    let v=crate::observe::observe_with_profile(&r,&p.profile);
    let (cw,ch,ox,oy)=p.map_layout(v.width,v.height);
    let crop=p.logical_damage_rect(ox+11*cw,oy+12*ch,11*cw,7*ch).unwrap();
    for i in 0..24 {
        p.game_at(&v,"Ground Arms: radius 1 and radius 2 controlled review",false,(i*50) as f64);
        let file=std::fs::File::create(dir.join(format!("ground-arms-{i:03}.png"))).unwrap();
        let mut enc=png::Encoder::new(file,p.width as u32,p.height as u32);
        enc.set_color(png::ColorType::Rgba);enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&p.pixels).unwrap();
    }
    let receipt=serde_json::json!({
        "source":"Controlled authored-room fixture, production observation and 1920x1080 Painter",
        "period_ms":1200,"frame_duration_ms":50,"frame_count":24,
        "frame_pattern":"ground-arms-%03d.png","crop":[crop.x,crop.y,crop.w,crop.h],
        "patches":PATCHES.map(|(cx,cy,r)| serde_json::json!({
            "center":[cx,cy],"radius":r,"tile_count":circle(cx,cy,r).count(),
            "cells":circle(cx,cy,r).collect::<Vec<_>>()
        }))
    });
    std::fs::write(dir.join("receipt.json"),serde_json::to_vec_pretty(&receipt).unwrap()).unwrap();
}
