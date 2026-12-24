// Import the hash - Purpose: SHA-256
use crate::directory_digest::directory_digest_of_bytes;
// Import the record - Purpose: The links to chain
use crate::record::Record;

// Define the enumeration called ChainStatus - Purpose: Three answers
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
// Write the names in snake case - Purpose: Report spelling
#[serde(rename_all = "snake_case")]
// List them - Purpose: No chain is not a broken chain
pub enum ChainStatus { Absent, Intact, Broken }

// Define a function called hash_chain_check with a record and an expected head - Purpose: Recompute every chain value
pub fn hash_chain_check(record: &Record, expected_head: Option<&str>) -> (ChainStatus, Option<String>) {
    // Conditional block: nothing to check - Purpose: The chain is optional
    if expected_head.is_none() && record.links.iter().all(|link| link.chain_sha256.is_none()) { return (ChainStatus::Absent, None); }
    // Start from the subject - Purpose: Ties the chain to the model
    let mut previous = directory_digest_of_bytes(record.subject.digest.as_bytes());
    // Loop block: recompute link by link - Purpose: Each value covers the one before
    for link in &record.links {
        // Compute the value - Purpose: Previous, role, name, digest, location
        previous = directory_digest_of_bytes(format!("{previous}\n{}\n{}\n{}\n{}\n", link.role.name(), link.name, link.digest.as_deref().unwrap_or(""), link.location.as_deref().unwrap_or("")).as_bytes());
        // Conditional block: differs or absent - Purpose: The record was edited
        if link.chain_sha256.as_deref() != Some(previous.as_str()) { return (ChainStatus::Broken, None); }
    }
    // Compare the saved head - Purpose: Catches a chain that was rewritten in full
    let status = if expected_head.is_some_and(|head| head != previous) { ChainStatus::Broken } else { ChainStatus::Intact };
    // Return status and head - Purpose: The head can be saved
    (status, Some(previous))
}
