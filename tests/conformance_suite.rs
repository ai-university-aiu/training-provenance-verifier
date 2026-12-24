// Share the helpers - Purpose: Run the program
mod common;

// Test: every conformance case - Purpose: Exact output and exit code, for any library that wraps the tool
#[test]
// Define the test called every_conformance_case_matches_byte_for_byte - Purpose: Exact output and exit code, for any library that wraps the tool
fn every_conformance_case_matches_byte_for_byte() {
    // Name the folder - Purpose: The published suite
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("conformance");
    // Collect the cases in order - Purpose: Deterministic run
    let mut cases: Vec<_> = std::fs::read_dir(root.join("cases")).unwrap().map(|entry| entry.unwrap().path()).collect();
    // Sort them - Purpose: Stable order
    cases.sort();
    // Require a real suite - Purpose: An empty folder must not pass
    assert!(cases.len() >= 8);
    // Loop block: run each case - Purpose: Compare both facts
    for case in cases {
        // Read a case file - Purpose: Three files describe a case
        let read = |name: &str| std::fs::read_to_string(case.join(name)).unwrap();
        // Read the arguments - Purpose: One per line
        let arguments = read("arguments.txt");
        // Run inside the inputs folder - Purpose: Relative paths
        let (code, output, _) = common::run(&root.join("inputs"), &arguments.lines().collect::<Vec<_>>());
        // Compare - Purpose: Byte for byte
        assert_eq!((code.to_string(), output), (read("expected_exit_code.txt").trim().to_string(), read("expected_output.txt")), "{}", case.display());
    }
}
