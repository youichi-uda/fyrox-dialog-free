# fyrox-dialog-free

Dialog/conversation system for [Fyrox](https://fyrox.rs) game engine.

Build RPG-style branching conversations without writing spaghetti code.

## Features

- **Dialog Graph** - Directed graph of dialog nodes (Text, Choice, Condition, Action, End)
- **Dialog Runner** - Pure-logic execution engine, UI-independent
- **Conditional Choices** - Show/hide choices based on game state via Blackboard conditions
- **Condition Branching** - Auto-route dialogs based on variables (has_key, quest_complete, etc.)
- **Action Nodes** - Set variables or emit custom events during conversations
- **Serializable** - Full serde support for save/load (JSON, MessagePack, etc.)
- **Localization-ready** - `locale_prefix` support for external string tables

## Quick Start

```rust
use fyrox_dialog_free::*;

let mut graph = DialogGraph::default();

let end = graph.add_node(DialogNode::new(DialogNodeKind::End));

let choice = graph.add_node(DialogNode::new(DialogNodeKind::Choice {
    prompt: String::new(),
    choices: vec![
        DialogChoice { text: "Buy".into(), condition: None, next: end },
        DialogChoice { text: "Sell".into(), condition: None, next: end },
    ],
}));

let greeting = graph.add_node(DialogNode::new(DialogNodeKind::Text {
    speaker: "Merchant".into(),
    text: "Welcome! What can I do for you?".into(),
    portrait: String::new(),
    auto_advance: false,
    auto_advance_delay: 0.0,
    next: choice,
}));
graph.entry_node = Some(greeting);

// Run the dialog
let mut runner = DialogRunner::new(graph, Blackboard::new());
runner.start();

match runner.current_state() {
    Some(DialogState::Text { speaker, text, .. }) => {
        println!("{}: {}", speaker, text);
        runner.advance(); // -> shows choices
    }
    _ => {}
}

match runner.current_state() {
    Some(DialogState::Choices { choices, .. }) => {
        println!("Choices: {:?}", choices);
        runner.choose(0); // select "Buy"
    }
    _ => {}
}
```

## Conditional Dialog Example

```rust
use fyrox_dialog_free::*;

let mut graph = DialogGraph::default();
let has_key = graph.add_node(DialogNode::new(DialogNodeKind::Text {
    speaker: "Guard".into(), text: "You may pass.".into(),
    portrait: String::new(), auto_advance: false, auto_advance_delay: 0.0,
    next: NodeId::NONE,
}));
let no_key = graph.add_node(DialogNode::new(DialogNodeKind::Text {
    speaker: "Guard".into(), text: "You need a key to enter.".into(),
    portrait: String::new(), auto_advance: false, auto_advance_delay: 0.0,
    next: NodeId::NONE,
}));
let check = graph.add_node(DialogNode::new(DialogNodeKind::Condition {
    condition: ConditionNode::Leaf(Condition::is_true("has_key")),
    if_true: has_key,
    if_false: no_key,
}));
graph.entry_node = Some(check);

let mut bb = Blackboard::new();
bb.set("has_key", BlackboardValue::Bool(true));

let mut runner = DialogRunner::new(graph, bb);
runner.start();
// -> "You may pass."
```

## Free vs Pro

| Feature | Free | Pro |
|---------|------|-----|
| Dialog Graph (Text, Choice, Condition, Action, End) | :white_check_mark: | :white_check_mark: |
| Dialog Runner (pure logic) | :white_check_mark: | :white_check_mark: |
| Blackboard Integration | :white_check_mark: | :white_check_mark: |
| Conditional Choices | :white_check_mark: | :white_check_mark: |
| Serde Serialization | :white_check_mark: | :white_check_mark: |
| Fyrox Editor Integration | :x: | :white_check_mark: |
| Visual Node Graph Editor | :x: | :white_check_mark: |
| DialogPlayer Script (drag & drop) | :x: | :white_check_mark: |
| .dialog Resource Hot-Reload | :x: | :white_check_mark: |
| Priority Support | :x: | :white_check_mark: |

**[Get the Pro version on Gumroad](https://gumroad.com/)** <!-- TODO: Replace with actual link -->

## License

MIT
