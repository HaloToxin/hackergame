//! Pane layout tree: the tiling model behind the terminal client.
//!
//! A layout is a binary tree. Leaves are panes; internal nodes split their
//! area between two children, either side-by-side (`LeftRight`) or stacked
//! (`TopBottom`). The focused pane is tracked by id, and every operation
//! (split, resize, close, focus move) is a pure function on this tree so it
//! can be unit-tested without a terminal.

use ratatui::layout::Rect;
use serde::{Deserialize, Serialize};

/// What a pane shows. [`PaneContent::Shell`], [`PaneContent::Log`],
/// [`PaneContent::Map`], and [`PaneContent::Editor`] work; Sandbox is
/// a selectable stub until its slice arrives (see `README.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaneContent {
    Shell,
    Log,
    Map,
    Sandbox,
    Editor,
}

impl PaneContent {
    pub fn name(self) -> &'static str {
        match self {
            PaneContent::Shell => "shell",
            PaneContent::Log => "log",
            PaneContent::Map => "map",
            PaneContent::Sandbox => "sandbox",
            PaneContent::Editor => "editor",
        }
    }

    /// Cycle to the next content type: shell -> log -> map -> sandbox ->
    /// editor.
    pub fn next(self) -> PaneContent {
        match self {
            PaneContent::Shell => PaneContent::Log,
            PaneContent::Log => PaneContent::Map,
            PaneContent::Map => PaneContent::Sandbox,
            PaneContent::Sandbox => PaneContent::Editor,
            PaneContent::Editor => PaneContent::Shell,
        }
    }

    /// True once the type has a working implementation in this slice.
    pub fn is_implemented(self) -> bool {
        matches!(
            self,
            PaneContent::Shell | PaneContent::Log | PaneContent::Map | PaneContent::Editor
        )
    }
}

/// How a split divides its area. Named for the arrangement, not for any
/// framework's convention: `LeftRight` puts children side by side,
/// `TopBottom` stacks them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SplitDirection {
    LeftRight,
    TopBottom,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pane {
    pub id: u32,
    pub content: PaneContent,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Node {
    Leaf(Pane),
    Split {
        direction: SplitDirection,
        /// Fraction of the area given to `first`. Clamped to [0.1, 0.9].
        ratio: f32,
        first: Box<Node>,
        second: Box<Node>,
    },
}

/// A direction for moving focus between panes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusDir {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Layout {
    pub root: Node,
    pub focused: u32,
    pub next_id: u32,
}

const MIN_RATIO: f32 = 0.1;
const MAX_RATIO: f32 = 0.9;

impl Layout {
    /// A single shell pane.
    pub fn new() -> Self {
        Layout {
            root: Node::Leaf(Pane {
                id: 1,
                content: PaneContent::Shell,
            }),
            focused: 1,
            next_id: 2,
        }
    }

    /// The default first-run dashboard: shell on the left, log on the right.
    pub fn default_dashboard() -> Self {
        let mut layout = Layout::new();
        layout.split_focused(SplitDirection::LeftRight);
        if let Node::Split { ratio, .. } = &mut layout.root {
            *ratio = 0.6;
        }
        layout.cycle_focused_content(); // new pane (focused): shell -> log
        layout.focused = 1;
        layout
    }

    /// Pane ids in left-to-right, top-to-bottom order.
    pub fn leaves(&self) -> Vec<u32> {
        let mut out = Vec::new();
        collect_leaves(&self.root, &mut out);
        out
    }

    pub fn focused_content(&self) -> Option<PaneContent> {
        find_pane(&self.root, self.focused).map(|p| p.content)
    }

    pub fn pane_content(&self, id: u32) -> Option<PaneContent> {
        find_pane(&self.root, id).map(|p| p.content)
    }

    /// Split the focused pane. The focused pane keeps its content in the
    /// first half; the new pane starts as a shell in the second half, and
    /// focus moves to it. Returns the new pane's id.
    pub fn split_focused(&mut self, direction: SplitDirection) -> u32 {
        let new_id = self.next_id;
        self.next_id += 1;
        let new_pane = Pane {
            id: new_id,
            content: PaneContent::Shell,
        };
        split_in(&mut self.root, self.focused, direction, new_pane);
        self.focused = new_id;
        new_id
    }

    /// Close the focused pane, promoting its sibling. Focus moves to the
    /// promoted sibling. The last remaining pane cannot be closed.
    /// Returns true if a pane was closed.
    pub fn close_focused(&mut self) -> bool {
        if matches!(self.root, Node::Leaf(_)) {
            return false;
        }
        let new_focus = sibling_first_leaf(&self.root, self.focused).unwrap_or(self.focused);
        let (replacement, removed) = remove_leaf(self.root.clone(), self.focused);
        if !removed {
            return false;
        }
        if let Some(node) = replacement {
            self.root = node;
            self.focused = new_focus;
            true
        } else {
            false
        }
    }

    /// Cycle the focused pane's content type (shell -> log -> sandbox ->
    /// editor -> shell).
    pub fn cycle_focused_content(&mut self) {
        if let Some(pane) = find_pane_mut(&mut self.root, self.focused) {
            pane.content = pane.content.next();
        }
    }

    /// Set the focused pane's content type directly (slice 01.6:
    /// `edit <name>` opens the focused pane as an editor).
    pub fn set_focused_content(&mut self, content: PaneContent) {
        if let Some(pane) = find_pane_mut(&mut self.root, self.focused) {
            pane.content = content;
        }
    }

    /// Grow or shrink the focused pane along `direction` by `delta`
    /// (fraction of the area, e.g. 0.05). Adjusts the deepest ancestor split
    /// with that direction; the focused pane's share grows when `delta` is
    /// positive. Returns true if any split was adjusted.
    pub fn resize_focused(&mut self, direction: SplitDirection, delta: f32) -> bool {
        let Some(path) = path_to(&self.root, self.focused) else {
            return false;
        };
        resize_in(&mut self.root, &path, direction, delta)
    }

    /// Screen rect of every leaf, in leaf order.
    pub fn leaf_rects(&self, area: Rect) -> Vec<(u32, Rect)> {
        let mut out = Vec::new();
        rects_in(&self.root, area, &mut out);
        out
    }

    /// Move focus to the nearest pane in `dir`, judged by shared edges
    /// (tmux-style): a candidate must overlap the current pane on the
    /// perpendicular axis and sit entirely beyond the shared edge.
    /// Returns true if focus moved.
    pub fn move_focus(&mut self, dir: FocusDir, area: Rect) -> bool {
        let rects = self.leaf_rects(area);
        let Some((_, current)) = rects.iter().find(|(id, _)| *id == self.focused) else {
            return false;
        };
        let mut best: Option<(u32, i32, i32)> = None; // (id, edge distance, center offset)
        for (id, rect) in &rects {
            if *id == self.focused {
                continue;
            }
            let candidate = match dir {
                FocusDir::Up => {
                    // Overlap horizontally; candidate's bottom at/above our top.
                    if !overlaps(current.x, current.width, rect.x, rect.width) {
                        continue;
                    }
                    let bottom = rect.y as i32 + rect.height as i32;
                    if bottom > current.y as i32 {
                        continue;
                    }
                    Some((current.y as i32 - bottom, (center_x(*rect) - center_x(*current)).abs()))
                }
                FocusDir::Down => {
                    if !overlaps(current.x, current.width, rect.x, rect.width) {
                        continue;
                    }
                    let top = rect.y as i32;
                    if top < current.y as i32 + current.height as i32 {
                        continue;
                    }
                    Some((top - (current.y as i32 + current.height as i32), (center_x(*rect) - center_x(*current)).abs()))
                }
                FocusDir::Left => {
                    if !overlaps(current.y, current.height, rect.y, rect.height) {
                        continue;
                    }
                    let right = rect.x as i32 + rect.width as i32;
                    if right > current.x as i32 {
                        continue;
                    }
                    Some((current.x as i32 - right, (center_y(*rect) - center_y(*current)).abs()))
                }
                FocusDir::Right => {
                    if !overlaps(current.y, current.height, rect.y, rect.height) {
                        continue;
                    }
                    let left = rect.x as i32;
                    if left < current.x as i32 + current.width as i32 {
                        continue;
                    }
                    Some((left - (current.x as i32 + current.width as i32), (center_y(*rect) - center_y(*current)).abs()))
                }
            };
            let Some((edge, offset)) = candidate else {
                continue;
            };
            // Closest shared edge wins; center offset breaks ties.
            if best.map_or(true, |(_, e, o)| (edge, offset) < (e, o)) {
                best = Some((*id, edge, offset));
            }
        }
        if let Some((id, _, _)) = best {
            self.focused = id;
            true
        } else {
            false
        }
    }
}

fn collect_leaves(node: &Node, out: &mut Vec<u32>) {
    match node {
        Node::Leaf(pane) => out.push(pane.id),
        Node::Split { first, second, .. } => {
            collect_leaves(first, out);
            collect_leaves(second, out);
        }
    }
}

fn first_leaf(node: &Node) -> u32 {
    match node {
        Node::Leaf(pane) => pane.id,
        Node::Split { first, .. } => first_leaf(first),
    }
}

fn find_pane(node: &Node, id: u32) -> Option<&Pane> {
    match node {
        Node::Leaf(pane) if pane.id == id => Some(pane),
        Node::Leaf(_) => None,
        Node::Split { first, second, .. } => {
            find_pane(first, id).or_else(|| find_pane(second, id))
        }
    }
}

fn find_pane_mut(node: &mut Node, id: u32) -> Option<&mut Pane> {
    match node {
        Node::Leaf(pane) if pane.id == id => Some(pane),
        Node::Leaf(_) => None,
        Node::Split { first, second, .. } => {
            find_pane_mut(first, id).or_else(|| find_pane_mut(second, id))
        }
    }
}

fn split_in(node: &mut Node, target: u32, direction: SplitDirection, new_pane: Pane) -> bool {
    match node {
        Node::Leaf(pane) if pane.id == target => {
            let old = Pane {
                id: pane.id,
                content: pane.content,
            };
            *node = Node::Split {
                direction,
                ratio: 0.5,
                first: Box::new(Node::Leaf(old)),
                second: Box::new(Node::Leaf(new_pane)),
            };
            true
        }
        Node::Leaf(_) => false,
        Node::Split { first, second, .. } => {
            // Only one child can contain the target; cloning the small Pane
            // for the first attempt is cheaper than a containment pre-pass.
            split_in(first, target, direction, new_pane.clone())
                || split_in(second, target, direction, new_pane)
        }
    }
}

/// Remove `target` from the tree. Returns the replacement subtree (None if
/// the whole tree was the target leaf) and whether anything was removed.
fn remove_leaf(node: Node, target: u32) -> (Option<Node>, bool) {
    match node {
        Node::Leaf(pane) => {
            if pane.id == target {
                (None, true)
            } else {
                (Some(Node::Leaf(pane)), false)
            }
        }
        Node::Split {
            direction,
            ratio,
            first,
            second,
        } => {
            let (new_first, removed_first) = remove_leaf(*first, target);
            if removed_first {
                return match new_first {
                    // Target was in `first` and it vanished: promote `second`.
                    None => (Some(*second), true),
                    Some(f) => (
                        Some(Node::Split {
                            direction,
                            ratio,
                            first: Box::new(f),
                            second,
                        }),
                        true,
                    ),
                };
            }
            // Target was not in `first`; new_first holds its original subtree.
            let first = new_first.expect("remove_leaf returns Some when nothing is removed");
            let (new_second, removed_second) = remove_leaf(*second, target);
            if removed_second {
                return match new_second {
                    None => (Some(first), true),
                    Some(s) => (
                        Some(Node::Split {
                            direction,
                            ratio,
                            first: Box::new(first),
                            second: Box::new(s),
                        }),
                        true,
                    ),
                };
            }
            let second =
                new_second.expect("remove_leaf returns Some when nothing is removed");
            (
                Some(Node::Split {
                    direction,
                    ratio,
                    first: Box::new(first),
                    second: Box::new(second),
                }),
                false,
            )
        }
    }
}

/// Path from the root to `target`: one entry per split, recording the split
/// direction and whether the path went through the first child.
fn path_to(node: &Node, target: u32) -> Option<Vec<(SplitDirection, bool)>> {
    match node {
        Node::Leaf(pane) => {
            if pane.id == target {
                Some(Vec::new())
            } else {
                None
            }
        }
        Node::Split {
            direction,
            first,
            second,
            ..
        } => {
            if let Some(mut path) = path_to(first, target) {
                path.insert(0, (*direction, true));
                Some(path)
            } else if let Some(mut path) = path_to(second, target) {
                path.insert(0, (*direction, false));
                Some(path)
            } else {
                None
            }
        }
    }
}

/// Adjust the deepest split on `path` whose direction matches, growing the
/// focused pane's share by `delta`. `path` is root-first.
fn resize_in(
    node: &mut Node,
    path: &[(SplitDirection, bool)],
    direction: SplitDirection,
    delta: f32,
) -> bool {
    if path.is_empty() {
        return false;
    }
    // Find the deepest matching split.
    let mut target_depth: Option<usize> = None;
    for (i, (dir, _)) in path.iter().enumerate() {
        if *dir == direction {
            target_depth = Some(i);
        }
    }
    let Some(depth) = target_depth else {
        return false;
    };
    // Descend to that split and adjust its ratio.
    let mut current = node;
    for (dir, is_first) in &path[..depth] {
        let _ = dir;
        current = match current {
            Node::Split { first, second, .. } => {
                if *is_first {
                    first
                } else {
                    second
                }
            }
            Node::Leaf(_) => return false,
        };
    }
    match current {
        Node::Split {
            ratio, first: _, ..
        } => {
            let is_first = path[depth].1;
            let change = if is_first { delta } else { -delta };
            *ratio = (*ratio + change).clamp(MIN_RATIO, MAX_RATIO);
            true
        }
        Node::Leaf(_) => false,
    }
}

fn rects_in(node: &Node, area: Rect, out: &mut Vec<(u32, Rect)>) {
    match node {
        Node::Leaf(pane) => out.push((pane.id, area)),
        Node::Split {
            direction,
            ratio,
            first,
            second,
        } => {
            let (a, b) = split_area(area, *direction, *ratio);
            rects_in(first, a, out);
            rects_in(second, b, out);
        }
    }
}

/// Split `area` into two rects. The first child gets `ratio` of the space
/// (rounded), the second gets the rest; each side keeps at least 1 cell.
fn split_area(area: Rect, direction: SplitDirection, ratio: f32) -> (Rect, Rect) {
    let ratio = ratio.clamp(MIN_RATIO, MAX_RATIO);
    match direction {
        SplitDirection::LeftRight => {
            let first_w = ((area.width as f32 * ratio).round() as u16)
                .clamp(1, area.width.saturating_sub(1).max(1));
            let second_w = area.width.saturating_sub(first_w);
            (
                Rect::new(area.x, area.y, first_w, area.height),
                Rect::new(area.x + first_w, area.y, second_w, area.height),
            )
        }
        SplitDirection::TopBottom => {
            let first_h = ((area.height as f32 * ratio).round() as u16)
                .clamp(1, area.height.saturating_sub(1).max(1));
            let second_h = area.height.saturating_sub(first_h);
            (
                Rect::new(area.x, area.y, area.width, first_h),
                Rect::new(area.x, area.y + first_h, area.width, second_h),
            )
        }
    }
}

/// First leaf of the sibling subtree of `target` — i.e. where focus should
/// land when `target` is closed. The sibling is taken at the leaf's
/// immediate parent split, so the search recurses into the child holding
/// the target before falling back to the other child. `None` when the tree
/// has no such sibling (single-pane tree, or target not present).
fn sibling_first_leaf(node: &Node, target: u32) -> Option<u32> {
    match node {
        Node::Leaf(_) => None,
        Node::Split { first, second, .. } => {
            if find_pane(first, target).is_some() {
                sibling_first_leaf(first, target).or_else(|| Some(first_leaf(second)))
            } else if find_pane(second, target).is_some() {
                sibling_first_leaf(second, target).or_else(|| Some(first_leaf(first)))
            } else {
                None
            }
        }
    }
}

/// True when the ranges [a, a + a_len) and [b, b + b_len) intersect.
fn overlaps(a: u16, a_len: u16, b: u16, b_len: u16) -> bool {
    a < b + b_len && b < a + a_len
}

fn center_x(rect: Rect) -> i32 {
    rect.x as i32 + rect.width as i32 / 2
}

fn center_y(rect: Rect) -> i32 {
    rect.y as i32 + rect.height as i32 / 2
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area() -> Rect {
        Rect::new(0, 0, 80, 24)
    }

    /// root: LeftRight split — A | (TopBottom split: B over C)
    fn three_pane() -> Layout {
        let mut layout = Layout::new();
        layout.split_focused(SplitDirection::LeftRight); // A=1, B=2 (focused)
        layout.split_focused(SplitDirection::TopBottom); // B=2, C=3 (focused)
        layout.focused = 1;
        layout
    }

    #[test]
    fn new_layout_is_a_single_shell_pane() {
        let layout = Layout::new();
        assert_eq!(layout.leaves(), vec![1]);
        assert_eq!(layout.focused, 1);
        assert_eq!(layout.focused_content(), Some(PaneContent::Shell));
    }

    #[test]
    fn default_dashboard_is_shell_and_log() {
        let layout = Layout::default_dashboard();
        assert_eq!(layout.leaves(), vec![1, 2]);
        assert_eq!(layout.pane_content(1), Some(PaneContent::Shell));
        assert_eq!(layout.pane_content(2), Some(PaneContent::Log));
        assert_eq!(layout.focused, 1);
    }

    #[test]
    fn split_focused_adds_a_pane_and_moves_focus() {
        let mut layout = Layout::new();
        let new_id = layout.split_focused(SplitDirection::LeftRight);
        assert_eq!(new_id, 2);
        assert_eq!(layout.leaves(), vec![1, 2]);
        assert_eq!(layout.focused, 2);
        assert_eq!(layout.pane_content(2), Some(PaneContent::Shell));
        assert_eq!(layout.next_id, 3);
    }

    #[test]
    fn close_focused_promotes_the_sibling() {
        let mut layout = three_pane();
        layout.focused = 3;
        assert!(layout.close_focused());
        assert_eq!(layout.leaves(), vec![1, 2]);
        assert_eq!(layout.focused, 2);
    }

    #[test]
    fn close_last_pane_is_a_noop() {
        let mut layout = Layout::new();
        assert!(!layout.close_focused());
        assert_eq!(layout.leaves(), vec![1]);
    }

    #[test]
    fn close_root_child_collapses_the_split() {
        let mut layout = Layout::new();
        layout.split_focused(SplitDirection::LeftRight);
        layout.focused = 1;
        assert!(layout.close_focused());
        assert_eq!(layout.leaves(), vec![2]);
        assert_eq!(layout.focused, 2);
    }

    #[test]
    fn cycle_content_walks_all_five_types() {
        let mut layout = Layout::new();
        let expected = [
            PaneContent::Log,
            PaneContent::Map,
            PaneContent::Sandbox,
            PaneContent::Editor,
            PaneContent::Shell,
        ];
        for want in expected {
            layout.cycle_focused_content();
            assert_eq!(layout.focused_content(), Some(want));
        }
    }

    #[test]
    fn resize_grows_the_focused_pane_and_clamps() {
        let mut layout = Layout::new();
        layout.split_focused(SplitDirection::LeftRight); // ratio 0.5, focus 2
        layout.focused = 1;
        assert!(layout.resize_focused(SplitDirection::LeftRight, 0.1));
        let rects = layout.leaf_rects(area());
        let w1 = rects.iter().find(|(id, _)| *id == 1).unwrap().1.width;
        assert_eq!(w1, 48); // 0.6 * 80
        // Keep growing: ratio clamps at 0.9, so pane 1 never exceeds 72 wide.
        for _ in 0..20 {
            layout.resize_focused(SplitDirection::LeftRight, 0.1);
        }
        let rects = layout.leaf_rects(area());
        let w1 = rects.iter().find(|(id, _)| *id == 1).unwrap().1.width;
        assert_eq!(w1, 72);
    }

    #[test]
    fn resize_with_no_matching_ancestor_is_a_noop() {
        let mut layout = Layout::new();
        layout.split_focused(SplitDirection::LeftRight);
        // No TopBottom split anywhere above the focused pane.
        assert!(!layout.resize_focused(SplitDirection::TopBottom, 0.1));
    }

    #[test]
    fn resize_shrinks_from_the_second_child() {
        let mut layout = Layout::new();
        layout.split_focused(SplitDirection::LeftRight); // focus 2 (second)
        assert!(layout.resize_focused(SplitDirection::LeftRight, 0.1));
        let rects = layout.leaf_rects(area());
        let w2 = rects.iter().find(|(id, _)| *id == 2).unwrap().1.width;
        assert_eq!(w2, 48); // growing the second child shrinks the ratio
    }

    #[test]
    fn leaf_rects_tile_the_area() {
        let layout = three_pane();
        let rects = layout.leaf_rects(area());
        // A: left 40 wide; B: right-top 40x12; C: right-bottom 40x12.
        assert_eq!(rects.len(), 3);
        let by_id = |id: u32| rects.iter().find(|(i, _)| *i == id).unwrap().1;
        assert_eq!(by_id(1), Rect::new(0, 0, 40, 24));
        assert_eq!(by_id(2), Rect::new(40, 0, 40, 12));
        assert_eq!(by_id(3), Rect::new(40, 12, 40, 12));
    }

    #[test]
    fn move_focus_follows_geometry() {
        let mut layout = three_pane();
        assert_eq!(layout.focused, 1);
        assert!(layout.move_focus(FocusDir::Right, area()));
        assert_eq!(layout.focused, 2);
        assert!(layout.move_focus(FocusDir::Down, area()));
        assert_eq!(layout.focused, 3);
        assert!(layout.move_focus(FocusDir::Left, area()));
        assert_eq!(layout.focused, 1);
        // Nothing above pane 1.
        assert!(!layout.move_focus(FocusDir::Up, area()));
        assert_eq!(layout.focused, 1);
    }

    #[test]
    fn content_cycle_does_not_change_other_panes() {
        let mut layout = three_pane();
        layout.focused = 2;
        layout.cycle_focused_content();
        assert_eq!(layout.pane_content(2), Some(PaneContent::Log));
        assert_eq!(layout.pane_content(1), Some(PaneContent::Shell));
        assert_eq!(layout.pane_content(3), Some(PaneContent::Shell));
    }
}
