use crate::{
    action::DialogAction,
    event::DialogEvent,
    graph::{DialogGraph, DialogNodeKind, NodeId},
};
use fyrox_ai_free::Blackboard;

/// The current state of the dialog runner, as seen by game code.
#[derive(Debug, Clone)]
pub enum DialogState {
    /// Displaying a text line.
    Text {
        speaker: String,
        text: String,
        portrait: String,
        auto_advance: bool,
        auto_advance_delay: f32,
    },

    /// Presenting choices.
    Choices {
        prompt: String,
        /// (original_index, text) pairs, filtered by conditions.
        choices: Vec<(usize, String)>,
    },

    /// The dialog has ended.
    Ended,
}

/// Pure-logic dialog execution engine. Traverses a [`DialogGraph`] and emits
/// [`DialogEvent`]s. No UI dependency — the game decides how to present dialog.
///
/// # Example
///
/// ```rust
/// use fyrox_dialog_free::*;
/// use fyrox_ai_free::Blackboard;
///
/// let mut graph = DialogGraph::default();
/// let end = graph.add_node(DialogNode::new(DialogNodeKind::End));
/// let text = graph.add_node(DialogNode::new(DialogNodeKind::Text {
///     speaker: "NPC".into(),
///     text: "Hello!".into(),
///     portrait: String::new(),
///     auto_advance: false,
///     auto_advance_delay: 0.0,
///     next: end,
/// }));
/// graph.entry_node = Some(text);
///
/// let mut runner = DialogRunner::new(graph, Blackboard::new());
/// runner.start();
/// // runner.current_state() => Some(DialogState::Text { .. })
/// runner.advance();
/// // runner.is_active() => false
/// ```
#[derive(Debug, Clone)]
pub struct DialogRunner {
    graph: DialogGraph,
    current_node: NodeId,
    blackboard: Blackboard,
    events: Vec<DialogEvent>,
    active: bool,
}

impl DialogRunner {
    /// Creates a new dialog runner.
    pub fn new(graph: DialogGraph, blackboard: Blackboard) -> Self {
        Self {
            graph,
            current_node: NodeId::NONE,
            blackboard,
            events: Vec::new(),
            active: false,
        }
    }

    /// Starts (or restarts) the dialog from the entry node.
    pub fn start(&mut self) {
        self.current_node = self.graph.entry_node.unwrap_or(NodeId::NONE);
        self.active = true;
        self.events.push(DialogEvent::Started);
        self.step_until_interactive();
    }

    /// Resets the runner to the entry node, discarding pending events.
    /// Equivalent to a fresh [`Self::start`] call on the current graph.
    pub fn reset(&mut self) {
        self.events.clear();
        self.current_node = NodeId::NONE;
        self.active = false;
        self.start();
    }

    /// Replaces the dialog graph and resets the runner against the new graph.
    /// The blackboard is preserved.
    pub fn set_graph(&mut self, graph: DialogGraph) {
        self.graph = graph;
        self.reset();
    }

    /// Jumps directly to `node_id`, skipping the usual traversal. Useful for
    /// save/load resume or scripted skips. Validates the id against the graph
    /// and walks any non-interactive nodes (Condition/Action) until landing on
    /// an interactive state. Does nothing if `node_id` is out of range.
    pub fn jump_to(&mut self, node_id: NodeId) {
        if node_id.is_some() && self.graph.get(node_id).is_none() {
            return;
        }
        self.current_node = node_id;
        self.active = true;
        self.step_until_interactive();
    }

    /// Advances past the current Text node.
    pub fn advance(&mut self) {
        if !self.active {
            return;
        }
        if let Some(node) = self.graph.get(self.current_node) {
            if let DialogNodeKind::Text { next, .. } = &node.kind {
                self.current_node = *next;
                self.step_until_interactive();
            }
        }
    }

    /// Selects a choice by its original index.
    pub fn choose(&mut self, index: usize) {
        if !self.active {
            return;
        }
        let next = self
            .graph
            .get(self.current_node)
            .and_then(|node| {
                if let DialogNodeKind::Choice { choices, .. } = &node.kind {
                    choices.get(index).map(|c| c.next)
                } else {
                    None
                }
            });

        if let Some(next) = next {
            self.events.push(DialogEvent::ChoiceSelected {
                node: self.current_node,
                index,
            });
            self.current_node = next;
            self.step_until_interactive();
        }
    }

    /// Returns the current dialog state.
    pub fn current_state(&self) -> Option<DialogState> {
        if !self.active {
            return None;
        }
        let node = self.graph.get(self.current_node)?;
        match &node.kind {
            DialogNodeKind::Text {
                speaker,
                text,
                portrait,
                auto_advance,
                auto_advance_delay,
                ..
            } => Some(DialogState::Text {
                speaker: speaker.clone(),
                text: text.clone(),
                portrait: portrait.clone(),
                auto_advance: *auto_advance,
                auto_advance_delay: *auto_advance_delay,
            }),
            DialogNodeKind::Choice { prompt, choices } => {
                let filtered: Vec<(usize, String)> = choices
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| {
                        c.condition
                            .as_ref()
                            .is_none_or(|cond| cond.evaluate(&self.blackboard))
                    })
                    .map(|(i, c)| (i, c.text.clone()))
                    .collect();
                Some(DialogState::Choices {
                    prompt: prompt.clone(),
                    choices: filtered,
                })
            }
            DialogNodeKind::End => Some(DialogState::Ended),
            _ => None,
        }
    }

    /// Whether a dialog is currently active.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Drains and returns all accumulated events.
    pub fn drain_events(&mut self) -> Vec<DialogEvent> {
        std::mem::take(&mut self.events)
    }

    /// Reference to the blackboard.
    pub fn blackboard(&self) -> &Blackboard {
        &self.blackboard
    }

    /// Mutable reference to the blackboard.
    pub fn blackboard_mut(&mut self) -> &mut Blackboard {
        &mut self.blackboard
    }

    /// Reference to the dialog graph.
    pub fn graph(&self) -> &DialogGraph {
        &self.graph
    }

    fn step_until_interactive(&mut self) {
        const MAX_STEPS: usize = 1000;
        for _ in 0..MAX_STEPS {
            if self.current_node.is_none() {
                self.active = false;
                self.events.push(DialogEvent::Ended);
                return;
            }

            let Some(node) = self.graph.get(self.current_node) else {
                self.active = false;
                self.events.push(DialogEvent::Ended);
                return;
            };

            match &node.kind {
                DialogNodeKind::Text {
                    speaker,
                    text,
                    portrait,
                    ..
                } => {
                    self.events.push(DialogEvent::LineStarted {
                        node: self.current_node,
                        speaker: speaker.clone(),
                        text: text.clone(),
                        portrait: portrait.clone(),
                    });
                    return;
                }
                DialogNodeKind::Choice { choices, .. } => {
                    let filtered: Vec<(usize, String)> = choices
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| {
                            c.condition
                                .as_ref()
                                .is_none_or(|cond| cond.evaluate(&self.blackboard))
                        })
                        .map(|(i, c)| (i, c.text.clone()))
                        .collect();
                    self.events.push(DialogEvent::ChoicesPresented {
                        node: self.current_node,
                        choices: filtered,
                    });
                    return;
                }
                DialogNodeKind::End => {
                    self.active = false;
                    self.events.push(DialogEvent::Ended);
                    return;
                }
                DialogNodeKind::Condition {
                    condition,
                    if_true,
                    if_false,
                } => {
                    let result = condition.evaluate(&self.blackboard);
                    let if_true = *if_true;
                    let if_false = *if_false;
                    self.current_node = if result { if_true } else { if_false };
                }
                DialogNodeKind::Action { action, next } => {
                    let next = *next;
                    self.execute_action(action.clone());
                    self.current_node = next;
                }
            }
        }

        self.active = false;
        self.events.push(DialogEvent::Ended);
    }

    fn execute_action(&mut self, action: DialogAction) {
        match action {
            DialogAction::SetVariable { key, value } => {
                self.blackboard.set(key, value);
            }
            DialogAction::EmitEvent {
                event_name,
                payload,
            } => {
                self.events.push(DialogEvent::CustomEvent {
                    name: event_name,
                    payload,
                });
            }
            DialogAction::Sequence(actions) => {
                for a in actions {
                    self.execute_action(a);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::*;
    use fyrox_ai_free::*;

    #[test]
    fn test_simple_text_then_end() {
        let mut graph = DialogGraph::default();
        let end = graph.add_node(DialogNode::new(DialogNodeKind::End));
        let text = graph.add_node(DialogNode::new(DialogNodeKind::Text {
            speaker: "NPC".into(),
            text: "Hello!".into(),
            portrait: String::new(),
            auto_advance: false,
            auto_advance_delay: 0.0,
            next: end,
        }));
        graph.entry_node = Some(text);

        let mut runner = DialogRunner::new(graph, Blackboard::new());
        runner.start();

        assert!(runner.is_active());
        match runner.current_state().unwrap() {
            DialogState::Text { speaker, text, .. } => {
                assert_eq!(speaker, "NPC");
                assert_eq!(text, "Hello!");
            }
            _ => panic!("Expected Text state"),
        }

        runner.advance();
        assert!(!runner.is_active());
    }

    #[test]
    fn test_choices() {
        let mut graph = DialogGraph::default();
        let end = graph.add_node(DialogNode::new(DialogNodeKind::End));
        let choice = graph.add_node(DialogNode::new(DialogNodeKind::Choice {
            prompt: "What do you want?".into(),
            choices: vec![
                DialogChoice { text: "Buy".into(), condition: None, next: end },
                DialogChoice { text: "Sell".into(), condition: None, next: end },
            ],
        }));
        graph.entry_node = Some(choice);

        let mut runner = DialogRunner::new(graph, Blackboard::new());
        runner.start();

        match runner.current_state().unwrap() {
            DialogState::Choices { choices, .. } => {
                assert_eq!(choices.len(), 2);
            }
            _ => panic!("Expected Choices"),
        }

        runner.choose(0);
        assert!(!runner.is_active());
    }

    #[test]
    fn test_condition_branching() {
        let mut graph = DialogGraph::default();
        let yes = graph.add_node(DialogNode::new(DialogNodeKind::Text {
            speaker: "NPC".into(), text: "You have the key!".into(),
            portrait: String::new(), auto_advance: false, auto_advance_delay: 0.0,
            next: NodeId::NONE,
        }));
        let no = graph.add_node(DialogNode::new(DialogNodeKind::Text {
            speaker: "NPC".into(), text: "You need a key.".into(),
            portrait: String::new(), auto_advance: false, auto_advance_delay: 0.0,
            next: NodeId::NONE,
        }));
        let cond = graph.add_node(DialogNode::new(DialogNodeKind::Condition {
            condition: ConditionNode::Leaf(Condition::is_true("has_key")),
            if_true: yes, if_false: no,
        }));
        graph.entry_node = Some(cond);

        let mut bb = Blackboard::new();
        bb.set("has_key", BlackboardValue::Bool(false));
        let mut runner = DialogRunner::new(graph.clone(), bb);
        runner.start();
        match runner.current_state().unwrap() {
            DialogState::Text { text, .. } => assert_eq!(text, "You need a key."),
            _ => panic!("Expected Text"),
        }

        let mut bb = Blackboard::new();
        bb.set("has_key", BlackboardValue::Bool(true));
        let mut runner = DialogRunner::new(graph, bb);
        runner.start();
        match runner.current_state().unwrap() {
            DialogState::Text { text, .. } => assert_eq!(text, "You have the key!"),
            _ => panic!("Expected Text"),
        }
    }

    #[test]
    fn test_action_sets_variable() {
        let mut graph = DialogGraph::default();
        let end = graph.add_node(DialogNode::new(DialogNodeKind::End));
        let action = graph.add_node(DialogNode::new(DialogNodeKind::Action {
            action: DialogAction::SetVariable {
                key: "quest_started".into(),
                value: BlackboardValue::Bool(true),
            },
            next: end,
        }));
        graph.entry_node = Some(action);

        let mut runner = DialogRunner::new(graph, Blackboard::new());
        runner.start();

        assert!(!runner.is_active());
        assert_eq!(runner.blackboard().get_bool("quest_started"), Some(true));
    }

    #[test]
    fn test_reset_returns_to_entry() {
        let mut graph = DialogGraph::default();
        let end = graph.add_node(DialogNode::end());
        let second = graph.add_node(DialogNode::text("NPC", "Two", end));
        let first = graph.add_node(DialogNode::text("NPC", "One", second));
        graph.entry_node = Some(first);

        let mut runner = DialogRunner::new(graph, Blackboard::new());
        runner.start();
        runner.advance(); // now on `second`
        match runner.current_state().unwrap() {
            DialogState::Text { text, .. } => assert_eq!(text, "Two"),
            _ => panic!("Expected Text"),
        }

        runner.reset();
        match runner.current_state().unwrap() {
            DialogState::Text { text, .. } => assert_eq!(text, "One"),
            _ => panic!("Expected Text"),
        }
        // Reset should also flush pending events and re-emit Started.
        let events = runner.drain_events();
        assert!(matches!(events.first(), Some(DialogEvent::Started)));
    }

    #[test]
    fn test_set_graph_swaps_and_resets() {
        let mut g1 = DialogGraph::default();
        let e1 = g1.add_node(DialogNode::end());
        let t1 = g1.add_node(DialogNode::text("A", "first graph", e1));
        g1.entry_node = Some(t1);

        let mut runner = DialogRunner::new(g1, Blackboard::new());
        runner.start();

        let mut g2 = DialogGraph::default();
        let e2 = g2.add_node(DialogNode::end());
        let t2 = g2.add_node(DialogNode::text("B", "second graph", e2));
        g2.entry_node = Some(t2);

        runner.set_graph(g2);
        match runner.current_state().unwrap() {
            DialogState::Text { speaker, text, .. } => {
                assert_eq!(speaker, "B");
                assert_eq!(text, "second graph");
            }
            _ => panic!("Expected Text"),
        }
    }

    #[test]
    fn test_jump_to_node() {
        let mut graph = DialogGraph::default();
        let end = graph.add_node(DialogNode::end());
        let middle = graph.add_node(DialogNode::text("NPC", "middle", end));
        let first = graph.add_node(DialogNode::text("NPC", "first", middle));
        graph.entry_node = Some(first);

        let mut runner = DialogRunner::new(graph, Blackboard::new());
        runner.start();

        runner.jump_to(middle);
        match runner.current_state().unwrap() {
            DialogState::Text { text, .. } => assert_eq!(text, "middle"),
            _ => panic!("Expected Text"),
        }

        // Jumping to NONE ends the dialog cleanly.
        runner.jump_to(NodeId::NONE);
        assert!(!runner.is_active());

        // Out-of-range id is a no-op (stays inactive).
        runner.jump_to(NodeId(9999));
        assert!(!runner.is_active());
    }

    #[test]
    fn test_serde_roundtrip() {
        let mut graph = DialogGraph::default();
        let end = graph.add_node(DialogNode::new(DialogNodeKind::End));
        let text = graph.add_node(DialogNode::new(DialogNodeKind::Text {
            speaker: "Merchant".into(), text: "Welcome!".into(),
            portrait: String::new(), auto_advance: false, auto_advance_delay: 0.0,
            next: end,
        }));
        graph.entry_node = Some(text);
        graph.name = "test_dialog".into();

        let json = serde_json::to_string(&graph).unwrap();
        let restored: DialogGraph = serde_json::from_str(&json).unwrap();

        assert_eq!(restored.name, "test_dialog");
        assert_eq!(restored.nodes.len(), 2);
        assert_eq!(restored.entry_node, Some(text));
    }
}
