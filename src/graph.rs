use crate::action::DialogAction;
use fyrox_ai_free::ConditionNode;
use serde::{Deserialize, Serialize};

/// A dialog graph resource. Contains a collection of dialog nodes forming a directed graph
/// that represents a conversation flow.
///
/// Nodes are stored in a `Vec` and referenced by index (`NodeId`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DialogGraph {
    /// All nodes in this dialog graph.
    pub nodes: Vec<DialogNode>,

    /// Index of the entry point node. Execution starts here.
    pub entry_node: Option<NodeId>,

    /// Human-readable name for this dialog (e.g., "blacksmith_greeting").
    pub name: String,

    /// Optional localization key prefix. If set, node text keys become
    /// `"{locale_prefix}.{node_index}"` for external localization lookup.
    #[serde(default)]
    pub locale_prefix: String,
}

impl DialogGraph {
    /// Adds a node to the graph and returns its `NodeId`.
    pub fn add_node(&mut self, node: DialogNode) -> NodeId {
        let id = NodeId(self.nodes.len());
        self.nodes.push(node);
        id
    }

    /// Returns a reference to the node at the given id, if valid.
    pub fn get(&self, id: NodeId) -> Option<&DialogNode> {
        self.nodes.get(id.0)
    }

    /// Returns a mutable reference to the node at the given id, if valid.
    pub fn get_mut(&mut self, id: NodeId) -> Option<&mut DialogNode> {
        self.nodes.get_mut(id.0)
    }
}

/// A lightweight node identifier (index into `DialogGraph::nodes`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NodeId(pub usize);

impl NodeId {
    /// A sentinel value representing "no node" / end of conversation.
    pub const NONE: NodeId = NodeId(usize::MAX);

    pub fn is_none(self) -> bool {
        self == Self::NONE
    }

    pub fn is_some(self) -> bool {
        self != Self::NONE
    }
}

impl Default for NodeId {
    fn default() -> Self {
        Self::NONE
    }
}

/// A single node in the dialog graph.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DialogNode {
    /// The logical node data.
    pub kind: DialogNodeKind,

    /// Position in visual editor canvas (not used at runtime).
    #[serde(default)]
    pub position: [f32; 2],

    /// Optional comment/annotation visible in the editor.
    #[serde(default)]
    pub comment: String,
}

impl DialogNode {
    /// Creates a new dialog node with the given kind.
    pub fn new(kind: DialogNodeKind) -> Self {
        Self {
            kind,
            position: [0.0, 0.0],
            comment: String::new(),
        }
    }

    /// Shortcut for a `Text` node with default portrait and no auto-advance.
    pub fn text(speaker: impl Into<String>, text: impl Into<String>, next: NodeId) -> Self {
        Self::new(DialogNodeKind::Text {
            speaker: speaker.into(),
            text: text.into(),
            portrait: String::new(),
            auto_advance: false,
            auto_advance_delay: 0.0,
            next,
        })
    }

    /// Shortcut for a `Choice` node with the given prompt and choices.
    pub fn choice(prompt: impl Into<String>, choices: Vec<DialogChoice>) -> Self {
        Self::new(DialogNodeKind::Choice {
            prompt: prompt.into(),
            choices,
        })
    }

    /// Shortcut for a `Condition` node branching on the given condition.
    pub fn condition(condition: ConditionNode, if_true: NodeId, if_false: NodeId) -> Self {
        Self::new(DialogNodeKind::Condition {
            condition,
            if_true,
            if_false,
        })
    }

    /// Shortcut for an `Action` node that runs `action` then continues to `next`.
    pub fn action(action: DialogAction, next: NodeId) -> Self {
        Self::new(DialogNodeKind::Action { action, next })
    }

    /// Shortcut for an `End` node terminating the dialog.
    pub fn end() -> Self {
        Self::new(DialogNodeKind::End)
    }
}

impl Default for DialogNode {
    fn default() -> Self {
        Self::new(DialogNodeKind::End)
    }
}

/// The logical content of a dialog node.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum DialogNodeKind {
    /// NPC/character speaks a line of text.
    Text {
        /// Speaker display name (or localization key).
        speaker: String,
        /// The dialog text (or localization key).
        text: String,
        /// Optional portrait/avatar resource path.
        #[serde(default)]
        portrait: String,
        /// If true, auto-advance after a delay.
        #[serde(default)]
        auto_advance: bool,
        /// Delay in seconds for auto-advance.
        #[serde(default)]
        auto_advance_delay: f32,
        /// Next node to go to.
        next: NodeId,
    },

    /// Player is presented with choices.
    Choice {
        /// Optional prompt text shown above choices.
        #[serde(default)]
        prompt: String,
        /// The list of choices.
        choices: Vec<DialogChoice>,
    },

    /// Conditional branch — evaluates a condition and follows one of two paths.
    Condition {
        /// The condition expression.
        condition: ConditionNode,
        /// Node if condition is true.
        if_true: NodeId,
        /// Node if condition is false.
        if_false: NodeId,
    },

    /// Executes a side-effect action, then continues.
    Action {
        /// The action to perform.
        action: DialogAction,
        /// Next node.
        next: NodeId,
    },

    /// Terminates the dialog.
    #[default]
    End,
}

/// A single choice option within a Choice node.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DialogChoice {
    /// Display text for this choice.
    pub text: String,

    /// Optional condition — if set, the choice only appears when the condition is true.
    #[serde(default)]
    pub condition: Option<ConditionNode>,

    /// Node to go to when selected.
    pub next: NodeId,
}

impl DialogChoice {
    /// Creates an unconditional choice with the given display text and target node.
    pub fn new(text: impl Into<String>, next: NodeId) -> Self {
        Self {
            text: text.into(),
            condition: None,
            next,
        }
    }

    /// Builder: attaches a visibility condition to this choice.
    pub fn with_condition(mut self, cond: ConditionNode) -> Self {
        self.condition = Some(cond);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fyrox_ai_free::{BlackboardValue, Condition};

    #[test]
    fn test_dialog_node_text_shortcut() {
        let n = DialogNode::text("NPC", "Hello!", NodeId(7));
        match n.kind {
            DialogNodeKind::Text {
                speaker,
                text,
                portrait,
                auto_advance,
                auto_advance_delay,
                next,
            } => {
                assert_eq!(speaker, "NPC");
                assert_eq!(text, "Hello!");
                assert_eq!(portrait, "");
                assert!(!auto_advance);
                assert_eq!(auto_advance_delay, 0.0);
                assert_eq!(next, NodeId(7));
            }
            _ => panic!("expected Text"),
        }
    }

    #[test]
    fn test_dialog_node_choice_shortcut() {
        let n = DialogNode::choice(
            "Pick one",
            vec![
                DialogChoice::new("A", NodeId(1)),
                DialogChoice::new("B", NodeId(2)),
            ],
        );
        match n.kind {
            DialogNodeKind::Choice { prompt, choices } => {
                assert_eq!(prompt, "Pick one");
                assert_eq!(choices.len(), 2);
                assert_eq!(choices[0].text, "A");
                assert_eq!(choices[1].next, NodeId(2));
            }
            _ => panic!("expected Choice"),
        }
    }

    #[test]
    fn test_dialog_node_condition_shortcut() {
        let cond = ConditionNode::Leaf(Condition::is_true("flag"));
        let n = DialogNode::condition(cond, NodeId(3), NodeId(4));
        match n.kind {
            DialogNodeKind::Condition {
                if_true, if_false, ..
            } => {
                assert_eq!(if_true, NodeId(3));
                assert_eq!(if_false, NodeId(4));
            }
            _ => panic!("expected Condition"),
        }
    }

    #[test]
    fn test_dialog_node_action_shortcut() {
        let action = DialogAction::SetVariable {
            key: "k".into(),
            value: BlackboardValue::Bool(true),
        };
        let n = DialogNode::action(action, NodeId(5));
        match n.kind {
            DialogNodeKind::Action { next, .. } => assert_eq!(next, NodeId(5)),
            _ => panic!("expected Action"),
        }
    }

    #[test]
    fn test_dialog_node_end_shortcut() {
        let n = DialogNode::end();
        assert!(matches!(n.kind, DialogNodeKind::End));
    }

    #[test]
    fn test_dialog_choice_new_and_with_condition() {
        let c = DialogChoice::new("Sure", NodeId(9));
        assert_eq!(c.text, "Sure");
        assert_eq!(c.next, NodeId(9));
        assert!(c.condition.is_none());

        let c2 = DialogChoice::new("Maybe", NodeId(10))
            .with_condition(ConditionNode::Leaf(Condition::is_true("ok")));
        assert!(c2.condition.is_some());
    }
}
