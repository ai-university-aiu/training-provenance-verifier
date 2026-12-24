// Import the error helpers - Purpose: A bad policy is a schema error
use crate::error_model::{error_model_schema, Outcome};
// Import the role - Purpose: The policy lists roles
use crate::record::Role;

// Define the structure called Policy - Purpose: The policy file
#[derive(serde::Deserialize)]
// Refuse unknown fields - Purpose: A misspelled field must not weaken a policy
#[serde(deny_unknown_fields)]
// List the fields - Purpose: Version and required roles
struct Policy { schema_version: u64, required_roles: Vec<Role> }

// Define a function called policy_default - Purpose: Without a policy three roles are required
pub fn policy_default() -> Vec<Role> { vec![Role::Dataset, Role::Code, Role::Configuration] }

// Define a function called policy_parse with bytes - Purpose: Read the required roles
pub fn policy_parse(bytes: &[u8]) -> Outcome<Vec<Role>> {
    // Parse strictly - Purpose: Refuse repeats
    let document = crate::strict_json::strict_json_parse(bytes).map_err(|error| error_model_schema(format!("the policy is not acceptable JSON: {error}")))?;
    // Fit the shape - Purpose: Unknown roles are refused
    let policy: Policy = serde_json::from_value(document).map_err(|error| error_model_schema(format!("the policy does not fit the schema: {error}")))?;
    // Conditional block: only version 1 - Purpose: Future forms must not be half read
    if policy.schema_version != 1 { return Err(error_model_schema("the policy schema_version must be 1")); }
    // Return the roles - Purpose: Done
    Ok(policy.required_roles)
}
