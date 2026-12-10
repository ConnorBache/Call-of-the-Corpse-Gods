use corpse_core::startup;
fn main(){
    let offset:usize=std::env::args().nth(1).unwrap().parse().unwrap();
    let n:usize=std::env::args().nth(2).unwrap().parse().unwrap();
    std::thread::scope(|s|{
        for lane in 0..4 {
            s.spawn(move|| {
                for i in (offset+lane..offset+n).step_by(4) {
                    let seed=format!("terrain-census-r52-{i:04}");
                    let result=startup::create_avatar_run_rooms_first_native(&seed)
                        .and_then(|mut r| { assert!(r.rooms_first_pale_outposts_birth.value_or(false) && r.rooms_first_corn_outposts_birth.value_or(false)); startup::ensure_floors(&mut r,40).map(|_|r.floors.len()) });
                    println!("RESULT {}",serde_json::json!({"seed":seed,"ok":matches!(result,Ok(40)),"failure":result.err()}));
                }
            });
        }
    });
}
