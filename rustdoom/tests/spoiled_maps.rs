//! Maps with numbers in them that lead nowhere, or round in circles.
//! They are refused when they are loaded.

mod common;

use common::spoil::{refusal, start, with_e1m1, MapLumps};
use rustdoom::play::player::TicCmd;
use rustdoom::rdata::RenderData;
use rustdoom::render::{Renderer, SCREENHEIGHT, SCREENWIDTH};
use rustdoom::wad::Wad;

/// Set in the number of a child that is a subsector.
const SUBSECTOR: i16 = i16::MIN;

// E1M1 has 236 nodes of 28 bytes, the last of them the root, and 237
// subsectors. The numbers of a node's children are its last two words.
const NODES: usize = 236;
const SUBSECTORS: i16 = 237;
const fn child(node: usize, side: usize) -> usize {
    28 * node + 24 + 2 * side
}

/// Draws the first view of a map and plays it for a second.
fn play(wad: &Wad) {
    let mut world = start(wad).unwrap();
    let mut data = RenderData::new(wad).unwrap();
    let mut renderer = Renderer::new(wad, &data).unwrap();
    let mut screen = vec![0u8; SCREENWIDTH * SCREENHEIGHT];
    for _ in 0..35 {
        world.run_demo_tic(&[TicCmd::default()]);
    }
    let (view, scene) = (world.view(0), world.scene(0));
    renderer.render_player_view(&mut world.level, wad, &mut data, &view, &scene, &mut screen);
}

#[test]
fn a_node_below_itself_is_refused() {
    let root = NODES as i16 - 1;
    assert_eq!(
        refusal(|map| map.put("NODES", child(0, 1), &[root])),
        "two ways lead to node 235"
    );
    // The root as its own child.
    assert_eq!(
        refusal(|map| map.put("NODES", child(NODES - 1, 0), &[root])),
        "two ways lead to node 235"
    );
}

#[test]
fn a_node_with_two_parents_is_refused() {
    // Both children of the root are the same node.
    let message = refusal(|map| {
        let at = child(NODES - 1, 0);
        let nodes = map.lump("NODES");
        nodes.copy_within(at..at + 2, at + 2);
    });
    assert!(message.starts_with("two ways lead to node "), "{message}");
}

#[test]
fn a_child_that_is_not_there_is_refused() {
    let put = |value: i16| refusal(|map| map.put("NODES", child(235, 0), &[value]));
    assert_eq!(
        put(NODES as i16),
        "node 235 leads to node 236, which is out of range (0..236)"
    );
    assert_eq!(
        put(SUBSECTOR | SUBSECTORS),
        "node 235 leads to subsector 237, which is out of range (0..237)"
    );
    // -1 stands for subsector 0 only where there are no nodes.
    assert_eq!(
        put(-1),
        "node 235 leads to subsector 32767, which is out of range (0..237)"
    );
}

#[test]
fn a_subsector_with_segs_that_are_not_there_is_refused() {
    // E1M1 has 732 segs. The words are the number of segs and the first.
    assert_eq!(
        refusal(|map| map.put("SSECTORS", 4, &[3, 730])),
        "subsector 1 has segs 730 to 733 of 0..732"
    );
    assert_eq!(
        refusal(|map| map.put("SSECTORS", 4, &[-1, 10])),
        "subsector 1 has segs 10 to 9 of 0..732"
    );
}

#[test]
fn a_map_without_subsectors_is_refused() {
    let message = refusal(|map| {
        map.lump("SSECTORS").clear();
        map.lump("NODES").clear();
    });
    assert_eq!(message, "the map has no subsectors");
}

#[test]
fn a_map_without_nodes_is_one_subsector() {
    play(&with_e1m1(|map| map.lump("NODES").clear()));
}

/// Nodes one below the other, on the side that everything in E1M1 is
/// on. The only subsector has no walls, so nothing ends the walk early.
fn chain(map: &mut MapLumps, depth: usize) {
    map.put("SSECTORS", 0, &[0, 0]);
    let nodes = map.lump("NODES");
    nodes.clear();
    for i in 0..depth {
        let below = if i == 0 { SUBSECTOR } else { i as i16 - 1 };
        // The dividing line, two boxes as wide as can be, the children.
        let huge = [i16::MAX, i16::MIN, i16::MIN, i16::MAX];
        let words = [&[0, 0, 0, 1][..], &huge, &huge, &[below, SUBSECTOR]].concat();
        nodes.extend(words.iter().flat_map(|v| v.to_le_bytes()));
    }
}

#[test]
fn a_deep_tree_is_played_and_a_deeper_one_is_refused() {
    play(&with_e1m1(|map| chain(map, 1024)));
    assert_eq!(
        refusal(|map| chain(map, 1025)),
        "the nodes are more than 1024 deep"
    );
}
