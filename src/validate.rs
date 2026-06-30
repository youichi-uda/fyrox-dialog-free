//! Static validation for [`DialogGraph`].
//!
//! [`DialogGraph::validate`] catches structural problems (missing entry, dangling
//! `next` references, empty Choice nodes, unreachable nodes, pure
//! Condition/Action cycles) before the runner is started, so authors can fix
//! authoring bugs at load time rather than mid-conversation.

use crate::graph::{DialogGraph, DialogNodeKind, NodeId};
use std::collections::{HashSet, VecDeque};

/// Errors produced by [`DialogGraph::validate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialogValidationError {
    /// `entry_node` is `None`.
    MissingEntry,
    /// A `next` / `if_true` / `if_false` references an out-of-range node.
    DanglingNext {
        from_node: NodeId,
        target: NodeId,
        max: usize,
    },
    /// A `Choice` node has zero choices.
    EmptyChoice { node: NodeId },
    /// A choice's `next` references an out-of-range node.
    DanglingChoice {
        node: NodeId,
        choice_index: usize,
        target: NodeId,
    },
    /// A node is not reachable from the entry node.
    UnreachableNode(NodeId),
    /// A cycle exists composed solely of `Condition` and `Action` nodes
    /// (would loop forever inside `step_until_interactive`).
    Cycle(Vec<NodeId>),
}

impl DialogGraph {
    /// Validates the structural integrity of this graph.
    ///
    /// Returns `Ok(())` if everything checks out, otherwise `Err` with all
    /// detected problems (validation does not stop at the first error).
    pub fn validate(&self) -> Result<(), Vec<DialogValidationError>> {
        let mut errors = Vec::new();
        let n = self.nodes.len();

        // 1. Entry node must be set.
        let Some(entry) = self.entry_node else {
            errors.push(DialogValidationError::MissingEntry);
            return Err(errors);
        };

        // entry itself must be a valid index (treated as DanglingNext from
        // sentinel NodeId::NONE for diagnostic purposes if not).
        if entry.is_none() || entry.0 >= n {
            errors.push(DialogValidationError::DanglingNext {
                from_node: NodeId::NONE,
                target: entry,
                max: n,
            });
            return Err(errors);
        }

        // Helper: is `id` a valid reference (in-range or the NONE sentinel)?
        let valid_target = |id: NodeId| id.is_none() || id.0 < n;

        // 2. Range-check every outgoing edge + check Choice nodes for emptiness.
        for (idx, node) in self.nodes.iter().enumerate() {
            let here = NodeId(idx);
            match &node.kind {
                DialogNodeKind::Text { next, .. } | DialogNodeKind::Action { next, .. } => {
                    if !valid_target(*next) {
                        errors.push(DialogValidationError::DanglingNext {
                            from_node: here,
                            target: *next,
                            max: n,
                        });
                    }
                }
                DialogNodeKind::Condition {
                    if_true, if_false, ..
                } => {
                    for t in [*if_true, *if_false] {
                        if !valid_target(t) {
                            errors.push(DialogValidationError::DanglingNext {
                                from_node: here,
                                target: t,
                                max: n,
                            });
                        }
                    }
                }
                DialogNodeKind::Choice { choices, .. } => {
                    if choices.is_empty() {
                        errors.push(DialogValidationError::EmptyChoice { node: here });
                    }
                    for (ci, c) in choices.iter().enumerate() {
                        if !valid_target(c.next) {
                            errors.push(DialogValidationError::DanglingChoice {
                                node: here,
                                choice_index: ci,
                                target: c.next,
                            });
                        }
                    }
                }
                DialogNodeKind::End => {}
            }
        }

        // 3. Reachability: BFS from entry, follow every outgoing edge.
        let mut reachable = HashSet::new();
        let mut queue = VecDeque::new();
        queue.push_back(entry);
        reachable.insert(entry);
        while let Some(id) = queue.pop_front() {
            if id.is_none() {
                continue;
            }
            let Some(node) = self.nodes.get(id.0) else {
                continue;
            };
            let push = |t: NodeId, set: &mut HashSet<NodeId>, q: &mut VecDeque<NodeId>| {
                if t.is_some() && t.0 < n && set.insert(t) {
                    q.push_back(t);
                }
            };
            match &node.kind {
                DialogNodeKind::Text { next, .. } | DialogNodeKind::Action { next, .. } => {
                    push(*next, &mut reachable, &mut queue);
                }
                DialogNodeKind::Condition {
                    if_true, if_false, ..
                } => {
                    push(*if_true, &mut reachable, &mut queue);
                    push(*if_false, &mut reachable, &mut queue);
                }
                DialogNodeKind::Choice { choices, .. } => {
                    for c in choices {
                        push(c.next, &mut reachable, &mut queue);
                    }
                }
                DialogNodeKind::End => {}
            }
        }
        for idx in 0..n {
            let id = NodeId(idx);
            if !reachable.contains(&id) {
                errors.push(DialogValidationError::UnreachableNode(id));
            }
        }

        // 4. Cycle detection across pure Condition/Action chains (these run
        //    inside step_until_interactive without yielding). A cycle here
        //    would burn through MAX_STEPS at runtime.
        //
        // DFS, tracking the path; if we re-enter a node already on the stack
        // via Condition/Action edges only, that's a cycle.
        let mut on_stack = vec![false; n];
        let mut visited = vec![false; n];
        let mut path = Vec::new();
        for start in 0..n {
            if !visited[start] {
                detect_cycle(self, NodeId(start), &mut visited, &mut on_stack, &mut path, &mut errors);
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

fn detect_cycle(
    graph: &DialogGraph,
    id: NodeId,
    visited: &mut [bool],
    on_stack: &mut [bool],
    path: &mut Vec<NodeId>,
    errors: &mut Vec<DialogValidationError>,
) {
    if id.is_none() || id.0 >= graph.nodes.len() {
        return;
    }
    visited[id.0] = true;
    on_stack[id.0] = true;
    path.push(id);

    let node = &graph.nodes[id.0];
    let targets: Vec<NodeId> = match &node.kind {
        DialogNodeKind::Action { next, .. } => vec![*next],
        DialogNodeKind::Condition {
            if_true, if_false, ..
        } => vec![*if_true, *if_false],
        // Text / Choice / End yield control to the player or terminate, so they
        // break any non-interactive loop — not part of cycle search.
        _ => return cleanup(on_stack, path, id),
    };

    for t in targets {
        if t.is_none() || t.0 >= graph.nodes.len() {
            continue;
        }
        if on_stack[t.0] {
            // Found a cycle: slice from where `t` first appears in path.
            if let Some(start_idx) = path.iter().position(|p| *p == t) {
                let cycle: Vec<NodeId> = path[start_idx..].to_vec();
                let err = DialogValidationError::Cycle(cycle);
                if !errors.contains(&err) {
                    errors.push(err);
                }
            }
        } else if !visited[t.0] {
            detect_cycle(graph, t, visited, on_stack, path, errors);
        }
    }

    cleanup(on_stack, path, id);
}

fn cleanup(on_stack: &mut [bool], path: &mut Vec<NodeId>, id: NodeId) {
    on_stack[id.0] = false;
    if let Some(last) = path.last() {
        if *last == id {
            path.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::DialogAction;
    use crate::graph::{DialogChoice, DialogNode};
    use fyrox_ai_free::{BlackboardValue, Condition, ConditionNode};

    #[test]
    fn validate_ok_simple_graph() {
        let mut g = DialogGraph::default();
        let end = g.add_node(DialogNode::end());
        let t = g.add_node(DialogNode::text("NPC", "hi", end));
        g.entry_node = Some(t);
        assert_eq!(g.validate(), Ok(()));
    }

    #[test]
    fn validate_missing_entry() {
        let mut g = DialogGraph::default();
        g.add_node(DialogNode::end());
        let errs = g.validate().unwrap_err();
        assert!(errs.contains(&DialogValidationError::MissingEntry));
    }

    #[test]
    fn validate_dangling_next() {
        let mut g = DialogGraph::default();
        let bad_target = NodeId(99);
        let t = g.add_node(DialogNode::text("NPC", "hi", bad_target));
        g.entry_node = Some(t);
        let errs = g.validate().unwrap_err();
        assert!(errs.iter().any(|e| matches!(
            e,
            DialogValidationError::DanglingNext { target, .. } if *target == bad_target
        )));
    }

    #[test]
    fn validate_empty_choice() {
        let mut g = DialogGraph::default();
        let c = g.add_node(DialogNode::choice("Pick", vec![]));
        g.entry_node = Some(c);
        let errs = g.validate().unwrap_err();
        assert!(errs
            .iter()
            .any(|e| matches!(e, DialogValidationError::EmptyChoice { node } if *node == c)));
    }

    #[test]
    fn validate_dangling_choice() {
        let mut g = DialogGraph::default();
        let end = g.add_node(DialogNode::end());
        let bad = NodeId(99);
        let c = g.add_node(DialogNode::choice(
            "Pick",
            vec![DialogChoice::new("ok", end), DialogChoice::new("nope", bad)],
        ));
        g.entry_node = Some(c);
        let errs = g.validate().unwrap_err();
        assert!(errs.iter().any(|e| matches!(
            e,
            DialogValidationError::DanglingChoice { choice_index: 1, target, .. } if *target == bad
        )));
    }

    #[test]
    fn validate_unreachable_node() {
        let mut g = DialogGraph::default();
        let end = g.add_node(DialogNode::end());
        let t = g.add_node(DialogNode::text("NPC", "hi", end));
        // Orphan node, never referenced.
        let orphan = g.add_node(DialogNode::text("NPC", "lost", end));
        g.entry_node = Some(t);
        let errs = g.validate().unwrap_err();
        assert!(errs.contains(&DialogValidationError::UnreachableNode(orphan)));
    }

    #[test]
    fn validate_cycle_via_action_chain() {
        // Two Action nodes pointing at each other — infinite loop in the
        // step_until_interactive loop.
        let mut g = DialogGraph::default();
        let placeholder = DialogAction::SetVariable {
            key: "x".into(),
            value: BlackboardValue::Bool(true),
        };
        let a0 = g.add_node(DialogNode::action(placeholder.clone(), NodeId(1)));
        let a1 = g.add_node(DialogNode::action(placeholder, a0));
        g.entry_node = Some(a0);
        let _ = a1;
        let errs = g.validate().unwrap_err();
        assert!(errs
            .iter()
            .any(|e| matches!(e, DialogValidationError::Cycle(_))));
    }

    #[test]
    fn validate_no_cycle_when_text_breaks_loop() {
        // Condition -> Text -> ... back to Condition does NOT loop at runtime
        // because Text yields, so it should not be reported as a cycle.
        let mut g = DialogGraph::default();
        let placeholder_cond = ConditionNode::Leaf(Condition::is_true("k"));
        let end = g.add_node(DialogNode::end());
        let cond_idx = NodeId(2);
        let txt = g.add_node(DialogNode::text("NPC", "hello", cond_idx));
        let cond = g.add_node(DialogNode::condition(placeholder_cond, txt, end));
        assert_eq!(cond, cond_idx);
        g.entry_node = Some(cond);

        let result = g.validate();
        // No cycles, no other errors.
        assert_eq!(result, Ok(()));
    }
}
