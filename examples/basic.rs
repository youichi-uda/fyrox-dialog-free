use fyrox_dialog_free::*;

fn main() {
    // Build a simple merchant dialog
    let mut graph = DialogGraph {
        name: "merchant_greeting".into(),
        ..Default::default()
    };

    // Create nodes bottom-up (end nodes first)
    let end = graph.add_node(DialogNode::new(DialogNodeKind::End));

    let buy_response = graph.add_node(DialogNode::new(DialogNodeKind::Text {
        speaker: "Merchant".into(),
        text: "Here are my wares! Take a look.".into(),
        portrait: String::new(),
        auto_advance: false,
        auto_advance_delay: 0.0,
        next: end,
    }));

    let sell_response = graph.add_node(DialogNode::new(DialogNodeKind::Text {
        speaker: "Merchant".into(),
        text: "Let me see what you've got...".into(),
        portrait: String::new(),
        auto_advance: false,
        auto_advance_delay: 0.0,
        next: end,
    }));

    let goodbye = graph.add_node(DialogNode::new(DialogNodeKind::Text {
        speaker: "Merchant".into(),
        text: "Come again!".into(),
        portrait: String::new(),
        auto_advance: false,
        auto_advance_delay: 0.0,
        next: end,
    }));

    let choices = graph.add_node(DialogNode::new(DialogNodeKind::Choice {
        prompt: String::new(),
        choices: vec![
            DialogChoice {
                text: "I'd like to buy something.".into(),
                condition: None,
                next: buy_response,
            },
            DialogChoice {
                text: "I have items to sell.".into(),
                condition: None,
                next: sell_response,
            },
            DialogChoice {
                text: "Never mind, goodbye.".into(),
                condition: None,
                next: goodbye,
            },
        ],
    }));

    let greeting = graph.add_node(DialogNode::new(DialogNodeKind::Text {
        speaker: "Merchant".into(),
        text: "Welcome to my shop, traveler! What can I do for you?".into(),
        portrait: String::new(),
        auto_advance: false,
        auto_advance_delay: 0.0,
        next: choices,
    }));

    graph.entry_node = Some(greeting);

    // Run the dialog
    let mut runner = DialogRunner::new(graph, Blackboard::new());
    runner.start();

    // Simulate: show greeting text
    match runner.current_state() {
        Some(DialogState::Text { speaker, text, .. }) => {
            println!("{}: {}", speaker, text);
        }
        _ => panic!("Expected text"),
    }

    // Advance past greeting
    runner.advance();

    // Show choices
    match runner.current_state() {
        Some(DialogState::Choices { choices, .. }) => {
            println!("\nChoices:");
            for (i, (_, text)) in choices.iter().enumerate() {
                println!("  {}. {}", i + 1, text);
            }
        }
        _ => panic!("Expected choices"),
    }

    // Player picks "Buy"
    println!("\n> Player selects: Buy");
    runner.choose(0);

    match runner.current_state() {
        Some(DialogState::Text { speaker, text, .. }) => {
            println!("{}: {}", speaker, text);
        }
        _ => panic!("Expected text"),
    }

    runner.advance();
    assert!(!runner.is_active());
    println!("\n[Dialog ended]");

    // Demonstrate serialization
    let graph_json = serde_json::to_string_pretty(&runner.graph()).unwrap();
    println!("\n--- Serialized dialog graph ---");
    println!("{}", &graph_json[..200.min(graph_json.len())]);
    println!("...");
}
