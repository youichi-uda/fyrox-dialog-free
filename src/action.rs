use fyrox_ai_free::BlackboardValue;
use serde::{Deserialize, Serialize};

/// An action that can be performed by an Action node.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DialogAction {
    /// Set a blackboard variable to a value.
    SetVariable {
        /// The variable key.
        key: String,
        /// The value to assign.
        value: BlackboardValue,
    },

    /// Emit a named event that game code can handle.
    EmitEvent {
        /// The event name.
        event_name: String,
        /// Optional payload string.
        #[serde(default)]
        payload: String,
    },

    /// Execute multiple actions in sequence.
    Sequence(Vec<DialogAction>),
}

impl Default for DialogAction {
    fn default() -> Self {
        Self::EmitEvent {
            event_name: String::new(),
            payload: String::new(),
        }
    }
}
