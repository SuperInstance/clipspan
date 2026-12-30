//! The chain: the root-to-terminal path of a clip's hierarchy.
//!
//! A chain is named by its terminal node. An `End Site` carries no name in
//! the file, so one is synthesised as `"<parent>/EndSite"`; a joint is
//! addressed by the name the file gave it. The chain's column indices are
//! the ones `pose_band_cert::profile::columns` assigns, and this module
//! checks that agreement rather than assuming it.

use bvh_canon::{Bvh, Channel, Node, NodeKind};
use fidelity_cert::Rational;
use honest_core::{Digest, Sha256};
use pose_band_cert::profile::{columns, decimal_to_rational, Column};

use crate::error::ClipError;
use crate::rot::Axis;

/// The domain tag hashed into every chain digest.
pub const CHAIN_DOMAIN: &[u8] = b"clipspan/chain/v0";

/// One node on the chain, with the columns it declares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// The node's name. Synthesised for an end site.
    pub name: String,
    /// What the node is.
    pub kind: NodeKind,
    /// The offset from the parent, as exact rationals in file units.
    pub offset: [Rational; 3],
    /// The position column of each axis, if the node declares one.
    pub position: [Option<usize>; 3],
    /// The rotation columns, in the order the file declared them.
    pub rotation: Vec<(Axis, usize)>,
    /// The scale column of each axis, if the node declares one.
    pub scale: [Option<usize>; 3],
}

impl Link {
    /// Every column this link reads, in declaration order.
    pub fn columns(&self) -> Vec<usize> {
        let mut out = Vec::new();
        for slot in self.position.iter().flatten() {
            out.push(*slot);
        }
        for (_, column) in &self.rotation {
            out.push(*column);
        }
        for slot in self.scale.iter().flatten() {
            out.push(*slot);
        }
        out
    }
}

/// A root-to-terminal path through a clip's hierarchy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chain {
    /// The links, root first, terminal last.
    pub links: Vec<Link>,
    /// The terminal node's name, as it was addressed.
    pub terminal: String,
    /// The digest of the chain declaration.
    pub digest: Digest,
}

impl Chain {
    /// The number of links on the chain.
    pub fn depth(&self) -> usize {
        self.links.len()
    }

    /// Every column the chain reads, sorted and de-duplicated.
    pub fn columns(&self) -> Vec<usize> {
        let mut out: Vec<usize> = self.links.iter().flat_map(|l| l.columns()).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Every rotation column the chain reads, sorted and de-duplicated.
    pub fn rotation_columns(&self) -> Vec<usize> {
        let mut out: Vec<usize> = self
            .links
            .iter()
            .flat_map(|l| l.rotation.iter().map(|(_, c)| *c))
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// One node of the flattened hierarchy, with its parent and first column.
struct Entry<'a> {
    node: &'a Node,
    col_start: usize,
    parent: Option<usize>,
    name: String,
}

fn flatten<'a>(
    node: &'a Node,
    parent: Option<usize>,
    parent_name: &str,
    counter: &mut usize,
    out: &mut Vec<Entry<'a>>,
) {
    let col_start = *counter;
    *counter += node.channels.len();
    let name = match (&node.name, node.kind) {
        (Some(name), _) => name.clone(),
        (None, NodeKind::End) => format!("{parent_name}/EndSite"),
        (None, _) => String::from("<unnamed>"),
    };
    let me = out.len();
    out.push(Entry {
        node,
        col_start,
        parent,
        name: name.clone(),
    });
    for child in &node.children {
        flatten(child, Some(me), &name, counter, out);
    }
}

fn axis_of(channel: Channel) -> Option<Axis> {
    match channel {
        Channel::Xrotation => Some(Axis::X),
        Channel::Yrotation => Some(Axis::Y),
        Channel::Zrotation => Some(Axis::Z),
        _ => None,
    }
}

fn link_of(entry: &Entry<'_>) -> Result<Link, ClipError> {
    let mut position = [None; 3];
    let mut rotation = Vec::new();
    let mut scale = [None; 3];
    for (i, channel) in entry.node.channels.iter().enumerate() {
        let column = entry.col_start + i;
        match channel {
            Channel::Xposition => position[0] = Some(column),
            Channel::Yposition => position[1] = Some(column),
            Channel::Zposition => position[2] = Some(column),
            Channel::Xscale => scale[0] = Some(column),
            Channel::Yscale => scale[1] = Some(column),
            Channel::Zscale => scale[2] = Some(column),
            other => {
                let axis = axis_of(*other).ok_or(ClipError::UnknownUnit)?;
                rotation.push((axis, column));
            }
        }
    }
    let mut offset = [Rational::zero(); 3];
    for (i, slot) in offset.iter_mut().enumerate() {
        *slot = decimal_to_rational(&entry.node.offset[i])?;
    }
    Ok(Link {
        name: entry.name.clone(),
        kind: entry.node.kind,
        offset,
        position,
        rotation,
        scale,
    })
}

fn digest_of(links: &[Link], terminal: &str) -> Digest {
    let mut hasher = Sha256::new();
    hasher.update(CHAIN_DOMAIN);
    hasher.update(terminal.as_bytes());
    hasher.update(&(links.len() as u64).to_le_bytes());
    for link in links {
        hasher.update(link.name.as_bytes());
        hasher.update(link.kind.as_str().as_bytes());
        for value in &link.offset {
            hasher.update(&value.num().to_le_bytes());
            hasher.update(&value.den().to_le_bytes());
        }
        for slot in link.position.iter().flatten() {
            hasher.update(b"p");
            hasher.update(&(*slot as u64).to_le_bytes());
        }
        for (axis, column) in &link.rotation {
            hasher.update(b"r");
            hasher.update(axis.as_str().as_bytes());
            hasher.update(&(*column as u64).to_le_bytes());
        }
        for slot in link.scale.iter().flatten() {
            hasher.update(b"s");
            hasher.update(&(*slot as u64).to_le_bytes());
        }
    }
    hasher.finalize()
}

/// Build the chain that ends at `terminal`.
///
/// Refuses a name the hierarchy does not carry, and refuses a name two nodes
/// carry: a chain that is not determined is not a chain.
pub fn build(bvh: &Bvh, terminal: &str) -> Result<Chain, ClipError> {
    let mut entries = Vec::new();
    let mut counter = 0usize;
    flatten(&bvh.root, None, "", &mut counter, &mut entries);

    // Cross-check the column numbering against pose-band-cert's own walk.
    let declared: Vec<Column> = columns(bvh);
    if declared.len() != counter {
        return Err(ClipError::UnknownUnit);
    }
    for entry in &entries {
        for (i, channel) in entry.node.channels.iter().enumerate() {
            let column = &declared[entry.col_start + i];
            if column.channel != *channel {
                return Err(ClipError::UnknownUnit);
            }
        }
    }

    let hits: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.name == terminal)
        .map(|(i, _)| i)
        .collect();
    let target = match hits.len() {
        0 => return Err(ClipError::NoSuchNode),
        1 => hits[0],
        _ => return Err(ClipError::AmbiguousNode),
    };

    let mut path = Vec::new();
    let mut cursor = Some(target);
    while let Some(index) = cursor {
        path.push(index);
        cursor = entries[index].parent;
    }
    path.reverse();

    let mut links = Vec::with_capacity(path.len());
    for index in path {
        links.push(link_of(&entries[index])?);
    }
    if links.is_empty() {
        return Err(ClipError::Empty);
    }
    let digest = digest_of(&links, terminal);
    Ok(Chain {
        links,
        terminal: String::from(terminal),
        digest,
    })
}

/// Every addressable node name in the hierarchy, in tree order.
pub fn node_names(bvh: &Bvh) -> Vec<String> {
    let mut entries = Vec::new();
    let mut counter = 0usize;
    flatten(&bvh.root, None, "", &mut counter, &mut entries);
    entries.into_iter().map(|e| e.name).collect()
}
