// Share the helpers - Purpose: The good example
mod common;

// Define a function called validator with a schema file name - Purpose: Load a published schema
fn validator(name: &str) -> jsonschema::Validator {
    // Read the schema - Purpose: From the schemas folder
    let text = std::fs::read(format!("{}/schemas/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    // Compile it - Purpose: Ready to check documents
    jsonschema::validator_for(&serde_json::from_slice(&text).unwrap()).unwrap()
}

// Test: published schemas describe the real documents - Purpose: The contract is true
#[test]
// Define the test called published_schemas_accept_what_the_program_reads_and_writes - Purpose: The contract is true
fn published_schemas_accept_what_the_program_reads_and_writes() {
    // Build the world - Purpose: Real documents
    let world = common::make_world("schemas");
    // Read the record - Purpose: An accepted input
    let record: serde_json::Value = serde_json::from_slice(&std::fs::read(world.folder.join("record.json")).unwrap()).unwrap();
    // Require the record schema to accept it - Purpose: Agreement
    assert!(validator("record.schema.json").is_valid(&record));
    // Require it to refuse an unknown role - Purpose: The schema is not empty
    assert!(!validator("record.schema.json").is_valid(&serde_json::json!({"schema_version":1,"subject":record["subject"],"links":[{"role":"weights","name":"x"}]})));
    // Require the report schema to accept a passing report - Purpose: Output contract
    assert!(validator("report.schema.json").is_valid(&common::verify(&world.folder).1));
    // Require the policy schema to accept a policy - Purpose: Input contract
    assert!(validator("policy.schema.json").is_valid(&serde_json::json!({"schema_version":1,"required_roles":["code"]})));
    // Run a failing command - Purpose: Get an error document
    let (_, _, error) = common::run(&world.folder, &["verify", "--model", "model.bin", "--record", "absent.json", "--format", "json"]);
    // Require the error schema to accept it - Purpose: Output contract
    assert!(validator("error_response.schema.json").is_valid(&serde_json::from_str(&error).unwrap()));
}
