//! Chain building: the file's own names, order and columns, and the
//! refusals for a chain that is not determined.

use bvh_canon::Bvh;
use clipspan::chain::{build, node_names};
use clipspan::error::ClipError;
use clipspan::rot::Axis;

const TWO_JOINT: &str = "\
HIERARCHY
ROOT root
{
  OFFSET 0 0 0
  CHANNELS 3 Zrotation Xrotation Yrotation
  JOINT arm
  {
    OFFSET 10 0 0
    CHANNELS 3 Zrotation Xrotation Yrotation
    End Site
    {
      OFFSET 1 0 0
    }
  }
}
MOTION
Frames: 1
Frame Time: 0.033333
0 0 0 0 0 0
";

const REORDERED: &str = "\
HIERARCHY
ROOT root
{
  OFFSET 0 0 0
  CHANNELS 3 Yrotation Zrotation Xrotation
  JOINT arm
  {
    OFFSET 10 0 0
    CHANNELS 3 Xrotation Yrotation Zrotation
    End Site
    {
      OFFSET 1 0 0
    }
  }
}
MOTION
Frames: 1
Frame Time: 0.033333
0 0 0 0 0 0
";

const DUPLICATE: &str = "\
HIERARCHY
ROOT root
{
  OFFSET 0 0 0
  CHANNELS 3 Zrotation Xrotation Yrotation
  JOINT hand
  {
    OFFSET 1 0 0
    CHANNELS 3 Zrotation Xrotation Yrotation
  }
  JOINT hand
  {
    OFFSET -1 0 0
    CHANNELS 3 Zrotation Xrotation Yrotation
  }
}
MOTION
Frames: 1
Frame Time: 0.033333
0 0 0 0 0 0 0 0 0
";

#[test]
fn builds_root_to_terminal_with_end_site_name() {
    let bvh = Bvh::parse(TWO_JOINT.as_bytes()).unwrap();
    let chain = build(&bvh, "arm/EndSite").unwrap();
    assert_eq!(chain.depth(), 3);
    assert_eq!(chain.terminal, "arm/EndSite");
    let names: Vec<&str> = chain.links.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["root", "arm", "arm/EndSite"]);
    assert_eq!(chain.columns(), vec![0, 1, 2, 3, 4, 5]);
    assert_eq!(chain.rotation_columns(), vec![0, 1, 2, 3, 4, 5]);
}

#[test]
fn rotation_order_is_the_files_declaration_order() {
    let bvh = Bvh::parse(TWO_JOINT.as_bytes()).unwrap();
    let chain = build(&bvh, "arm").unwrap();
    assert_eq!(
        chain.links[0].rotation,
        vec![(Axis::Z, 0), (Axis::X, 1), (Axis::Y, 2)]
    );

    let reordered = Bvh::parse(REORDERED.as_bytes()).unwrap();
    let chain2 = build(&reordered, "arm").unwrap();
    assert_eq!(
        chain2.links[0].rotation,
        vec![(Axis::Y, 0), (Axis::Z, 1), (Axis::X, 2)]
    );
    assert_eq!(
        chain2.links[1].rotation,
        vec![(Axis::X, 3), (Axis::Y, 4), (Axis::Z, 5)]
    );
    // Different declarations are different chains, digest-wise.
    assert_ne!(chain.digest, chain2.digest);
}

#[test]
fn absent_terminal_is_refused() {
    let bvh = Bvh::parse(TWO_JOINT.as_bytes()).unwrap();
    assert_eq!(build(&bvh, "nose"), Err(ClipError::NoSuchNode));
}

#[test]
fn duplicate_terminal_is_refused() {
    let bvh = Bvh::parse(DUPLICATE.as_bytes()).unwrap();
    assert_eq!(build(&bvh, "hand"), Err(ClipError::AmbiguousNode));
}

#[test]
fn node_names_walks_the_tree() {
    let bvh = Bvh::parse(TWO_JOINT.as_bytes()).unwrap();
    assert_eq!(node_names(&bvh), ["root", "arm", "arm/EndSite"]);
}

#[test]
fn offsets_are_exact_rationals() {
    let bvh = Bvh::parse(TWO_JOINT.as_bytes()).unwrap();
    let chain = build(&bvh, "arm/EndSite").unwrap();
    assert_eq!(chain.links[1].offset[0].num(), 10);
    assert_eq!(chain.links[1].offset[0].den(), 1);
    assert_eq!(chain.links[2].offset[0].num(), 1);
}
