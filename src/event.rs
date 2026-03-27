use crate::graph::NodeId;

/// Events emitted by [`crate::runner::DialogRunner`] during dialog execution.
#[derive(Debug, Clone)]
pub enum DialogEvent {
    /// The dialog has started.
    Started,

    /// A new text line is being presented.
    LineStarted {
        node: NodeId,
        speaker: String,
        text: String,
        portrait: String,
    },

    /// Player is being presented with choices.
    ChoicesPresented {
        node: NodeId,
        /// (original_index, text) pairs, filtered by conditions.
        choices: Vec<(usize, String)>,
    },

    /// Player selected a choice.
    ChoiceSelected {
        node: NodeId,
        index: usize,
    },

    /// A custom event was emitted by an Action node.
    CustomEvent {
        name: String,
        payload: String,
    },

    /// The dialog has ended.
    Ended,
}
