//! What a map must hold to for the game to trust it.
//!
//! The original follows the numbers in a map wherever they lead. The
//! lists and trees that are walked over and over are looked through
//! once here, when the map is loaded, and a map that would lead out of
//! them, or round in circles, is refused.

use super::{bad, BlockMap, Line, Node, SubSector, ML_TWOSIDED, NF_SUBSECTOR};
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

/// Every line has a front, and one that is flagged as two sided has a
/// back. The original follows the side number -1 to whatever lies
/// before the list of sides.
pub(super) fn check_lines(lines: &[Line]) -> Result<(), WadError> {
    for (i, line) in lines.iter().enumerate() {
        if line.frontsector.is_none() {
            return Err(bad(format!("line {i} has no front side")));
        }
        if line.flags & ML_TWOSIDED != 0 && line.backsector.is_none() {
            return Err(bad(format!(
                "line {i} is flagged as two sided and has no back side"
            )));
        }
    }
    Ok(())
}

/// The list of each square of the blockmap is in the lump, holds only
/// numbers of lines that are there, and ends with -1.
///
/// The size of the grid has been checked before, by `P_LoadBlockMap`.
pub(super) fn check_blocklists(blockmap: &BlockMap, lines: usize) -> Result<(), WadError> {
    // From the end of the lump to its start: does a list that starts
    // here come to its end? Lists may share their tails, so this looks
    // at each word once and not at each list.
    let mut ends = vec![false; blockmap.lump.len()];
    let mut ended = false;
    for (at, &entry) in blockmap.lump.iter().enumerate().rev() {
        ended = entry == -1 || (ended && entry >= 0 && (entry as usize) < lines);
        ends[at] = ended;
    }

    let squares = (blockmap.width * blockmap.height) as usize;
    for (square, &offset) in blockmap.offsets()[..squares].iter().enumerate() {
        if !ends.get(offset as u16 as usize).is_some_and(|&ends| ends) {
            return Err(bad(format!(
                "the blockmap's list of lines for square {square} is not good"
            )));
        }
    }
    Ok(())
}
