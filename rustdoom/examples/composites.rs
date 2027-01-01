//! Prints the size and a hash of every texture's composite columns,
//! for comparing with the C game.
//!
//!     cargo run --example composites doom1.wad

use rustdoom::rdata::RenderData;
use rustdoom::wad::Wad;

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: composites <file.wad>");
    let mut wad = Wad::new();
    wad.add_file(&path).expect("the WAD should load");
    let mut data = RenderData::new(&wad).expect("the textures should load");

    for tex in 0..data.textures.len() {
        let size = data.textures[tex].compositesize as usize;
        if size == 0 {
            println!("COMP {tex} 0 -");
            continue;
        }
        let composite = data.composite(&wad, tex as i32);
        let hash = composite[..size]
            .iter()
            .fold(2166136261u32, |h, &b| (h ^ b as u32).wrapping_mul(16777619));
        println!("COMP {tex} {size} {hash:08x}");
    }
}
