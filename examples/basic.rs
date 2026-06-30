use fyrox_dialog_free::*;

fn main() {
    // Build a simple merchant dialog
    let mut graph = DialogGraph {
        name: "merchant_greeting".into(),
        ..Default::default()
    };

    // Create nodes bottom-up (end nodes first)
    let end = graph.add_node(DialogNode::end());

    let buy_response =
        graph.add_node(DialogNode::text("Merchant", "Here are my wares! Take a look.", end));

    let sell_response =
        graph.add_node(DialogNode::text("Merchant", "Let me see what you've got...", end));

    let goodbye = graph.add_node(DialogNode::text("Merchant", "Come again!", end));

    let choices = graph.add_node(DialogNode::choice(
        "",
        vec![
            DialogChoice::new("I'd like to buy something.", buy_response),
            DialogChoice::new("I have items to sell.", sell_response),
            DialogChoice::new("Never mind, goodbye.", goodbye),
        ],
    ));

    let greeting = graph.add_node(DialogNode::text(
        "Merchant",
        "Welcome to my shop, traveler! What can I do for you?",
        choices,
    ));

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
