//! What a map must hold to for the game to trust it.
//!
//! The original follows the numbers in a map wherever they lead. The
//! lists and trees that are walked over and over are looked through
//! once here, when the map is loaded, and a map that would lead out of
//! them, or round in circles, is refused.

use super::{bad, Node, SubSector, NF_SUBSECTOR};
use crate::wad::WadError;

/// How deep the tree of nodes may be. It is walked by functions that
/// call themselves (`R_RenderBSPNode`, `P_CrossBSPNode`), which takes
/// some of the stack for each step down. The deepest tree in the
/// shareware game has 19 steps, and the worst a node builder can make
/// of a big map some hundreds.
const MAXDEPTH: usize = 1024;

/// The segs of each subsector have to be there.
pub(super) fn check_subsectors(subsectors: &[SubSector], segs: usize) -> Result<(), WadError> {
    for (i, ss) in subsectors.iter().enumerate() {
        let (first, count) = (ss.firstline as i32, ss.numlines as i32);
        if first < 0 || count < 0 || (first + count) as usize > segs {
            return Err(bad(format!(
                "subsector {i} has segs {first} to {} of 0..{segs}",
                first + count
            )));
        }
    }
    Ok(())
}

/// The nodes have to be a tree: walked down from the last one, which is
/// the root, no node comes up twice, and every branch ends in a
/// subsector that is there. Nodes that are never reached do no harm.
///
/// A map without nodes is one subsector, and is a case of its own in
/// the original too.
pub(super) fn check_nodes(nodes: &[Node], subsectors: usize) -> Result<(), WadError> {
    if subsectors == 0 {
        return Err(bad("the map has no subsectors".to_string()));
    }
    let Some(root) = nodes.len().checked_sub(1) else {
        return Ok(());
    };
    if root >= NF_SUBSECTOR as usize {
        return Err(bad(format!("the map has too many nodes ({})", nodes.len())));
    }

    let mut reached = vec![false; nodes.len()];
    reached[root] = true;
    let mut waiting = vec![(root, 1)];
    while let Some((num, depth)) = waiting.pop() {
        if depth > MAXDEPTH {
            return Err(bad(format!("the nodes are more than {MAXDEPTH} deep")));
        }
        for child in nodes[num].children {
            let (number, count, what) = if child & NF_SUBSECTOR != 0 {
                ((child & !NF_SUBSECTOR) as usize, subsectors, "subsector")
            } else {
                (child as usize, nodes.len(), "node")
            };
            if number >= count {
                return Err(bad(format!(
                    "node {num} leads to {what} {number}, which is out of range (0..{count})"
                )));
            }
            if child & NF_SUBSECTOR == 0 {
                if std::mem::replace(&mut reached[number], true) {
                    return Err(bad(format!("two ways lead to node {number}")));
                }
                waiting.push((number, depth + 1));
            }
        }
    }
    Ok(())
}
