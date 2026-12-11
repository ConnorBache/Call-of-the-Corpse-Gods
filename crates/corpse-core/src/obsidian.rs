//! Obsidian is an authored wall finish, not a different passability class.
use crate::Floor;

pub const MATERIAL: &str="Obsidian";

pub fn wall_at(f:&Floor, at:usize)->bool {
    f.tiles.get(at).is_some_and(|t|t=="wall")
        && f.rooms_first_materials.as_ref().and_then(|m|m.get(at))
            .and_then(Option::as_deref)==Some(MATERIAL)
}

pub(crate) fn eligible(biome:usize)->bool {matches!(biome,10|12|13)}

#[test]
fn obsidian_finish_is_not_a_wall_after_it_is_destroyed() {
    let mut floor=Floor {tiles:vec!["wall".into(),"wall".into()], ..Default::default()};
    floor.rooms_first_materials=vec![Some(MATERIAL.into()),None].into();
    assert!(wall_at(&floor,0));
    assert!(!wall_at(&floor,1));
    floor.tiles[0]="floor".into();
    assert!(!wall_at(&floor,0));
}
