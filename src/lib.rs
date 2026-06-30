//! Dialog/conversation system for the Fyrox game engine (free version).
//!
//! Build RPG-style branching conversations with a node-based dialog graph.
//! The runner is UI-independent — you decide how to present dialogs (text box, visual novel,
//! speech bubbles, etc.).
//!
//! Uses [`fyrox_ai_free`] for the Blackboard and Condition system.

pub mod action;
pub mod event;
pub mod graph;
pub mod runner;
pub mod validate;

pub use action::DialogAction;
pub use event::DialogEvent;
pub use graph::{DialogChoice, DialogGraph, DialogNode, DialogNodeKind, NodeId};
pub use runner::{DialogRunner, DialogState};
pub use validate::DialogValidationError;

// Re-export AI types that users will need.
pub use fyrox_ai_free::{Blackboard, BlackboardValue, Condition, ConditionNode};
