//! Makes sure that the three lists of commands agree. A command that is not in
//! one of them compiles, but fails when the window calls it.

use std::collections::BTreeSet;

/// Commands in the `generate_handler!` list of `main.rs`.
fn handlers() -> BTreeSet<String> {
    include_str!("../src/main.rs")
        .lines()
        .filter_map(|line| line.trim().strip_prefix("commands::"))
        .map(|command| command.trim_end_matches(',').to_owned())
        .collect()
}

#[test]
fn the_window_can_call_each_command_and_nothing_else() {
    let capability = include_str!("../capabilities/main.json");
    let permitted: BTreeSet<_> = capability
        .split('"')
        .filter_map(|word| word.strip_prefix("allow-"))
        .map(|command| command.replace('-', "_"))
        .collect();
    assert!(!permitted.is_empty());
    assert_eq!(permitted, handlers());
}

#[test]
fn the_build_script_knows_each_command() {
    let script = include_str!("../build.rs");
    for command in handlers() {
        assert!(script.contains(&format!("\"{command}\"")), "{command}");
    }
}
