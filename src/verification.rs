// Import the seam - Purpose: Every file question goes through it
use crate::artifact_source::{ArtifactSource, CheckOutcome, CheckRequest, CheckStatus};
// Import the error helpers - Purpose: An unreadable model ends the run
use crate::error_model::{error_model_unreadable, Outcome};
// Import the chain check - Purpose: Part of the verdict
use crate::hash_chain::{hash_chain_check, ChainStatus};
// Import the record types - Purpose: What is verified
use crate::record::{record_parse_digest, Record, Role};
// Import serialization - Purpose: The report is JSON
use serde::Serialize;

// Define the enumeration called Verdict - Purpose: The overall answer
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
// Write the names in snake case - Purpose: Report spelling
#[serde(rename_all = "snake_case")]
// List them - Purpose: Pass, finding or incomplete
pub enum Verdict { AllLinksVerified, Failed, IncompleteEvidence }

// Define the structure called ItemReport - Purpose: The result for the model or one link
#[derive(Debug, Clone, Serialize)]
// List the fields - Purpose: Fixed order for identical output
pub struct ItemReport { pub role: String, pub name: String, pub location: Option<String>, pub expected_digest: Option<String>, pub computed_digest: Option<String>, pub status: String, pub detail: String }

// Define the structure called Report - Purpose: The whole result
#[derive(Debug, Clone, Serialize)]
// List the fields - Purpose: No time stamps, so runs repeat
pub struct Report { pub schema_version: u64, pub tool: String, pub tool_version: String, pub verdict: Verdict, pub subject: ItemReport, pub links: Vec<ItemReport>, pub missing_required_roles: Vec<Role>, pub hash_chain: ChainStatus, pub chain_head: Option<String>, pub note: String }

// Define the constant called HONEST_NOTE - Purpose: Every report states the limit
pub const HONEST_NOTE: &str = "A pass shows that the named inputs exist and match; it does not show that training used them.";

// Define a function called verification_item with a role, name, location, digest and outcome - Purpose: One report line
fn verification_item(role: &str, name: &str, location: Option<&str>, expected: Option<&str>, outcome: CheckOutcome) -> ItemReport {
    // Spell the status - Purpose: Report words
    let status = match outcome.status { CheckStatus::Verified => "verified", CheckStatus::Mismatch => "mismatch", CheckStatus::MissingEvidence => "missing_evidence" };
    // Build the item - Purpose: Copy the facts
    ItemReport { role: role.into(), name: name.into(), location: location.map(String::from), expected_digest: expected.map(String::from), computed_digest: outcome.computed, status: status.into(), detail: outcome.detail }
}

// Define a function called verification_ask with a source, role, digest and location - Purpose: Turn texts into one question
fn verification_ask(source: &dyn ArtifactSource, role: Option<Role>, digest: &str, location: &str) -> Outcome<CheckOutcome> {
    // Split the digest - Purpose: The record reader already checked it
    let (kind, expected) = record_parse_digest(digest).ok_or_else(|| crate::error_model::error_model_internal("an unchecked digest reached the verifier"))?;
    // Ask - Purpose: Through the seam
    source.artifact_source_check(&CheckRequest { role, kind, expected, location })
}

// Define a function called verification_run with the record, roles, model, head and sources - Purpose: Judge every claim
pub fn verification_run(record: &Record, required_roles: &[Role], model_location: &str, expected_head: Option<&str>, model_source: &dyn ArtifactSource, link_source: &dyn ArtifactSource) -> Outcome<Report> {
    // Check the model first - Purpose: It is the subject of the record
    let outcome = verification_ask(model_source, None, &record.subject.digest, model_location)?;
    // Conditional block: unreadable model - Purpose: There is nothing to judge
    if outcome.status == CheckStatus::MissingEvidence { return Err(error_model_unreadable(format!("the model cannot be read: {}", outcome.detail))); }
    // Report the model - Purpose: Its location is the command argument and is left out so output repeats across machines
    let subject = verification_item("subject", &record.subject.name, None, Some(&record.subject.digest), outcome);
    // Start the link list - Purpose: Record order
    let mut links = Vec::new();
    // Loop block: judge each link - Purpose: One failure does not stop the others
    for link in &record.links {
        // Conditional block: ask only when there is evidence to ask about - Purpose: Absent evidence is never a pass
        let outcome = match (&link.digest, &link.location) {
            // Arm for a complete link - Purpose: Recompute
            (Some(digest), Some(location)) => verification_ask(link_source, Some(link.role), digest, location)?,
            // Arm for an incomplete link - Purpose: Say which part is absent
            (digest, _) => CheckOutcome { status: CheckStatus::MissingEvidence, computed: None, detail: format!("the link has no {}", if digest.is_none() { "digest" } else { "location" }) },
        };
        // Keep the result - Purpose: One line per link
        links.push(verification_item(link.role.name(), &link.name, link.location.as_deref(), link.digest.as_deref(), outcome));
    }
    // Find roles with no link - Purpose: A dropped claim is a finding
    let missing_required_roles: Vec<Role> = required_roles.iter().copied().filter(|role| !record.links.iter().any(|link| link.role == *role)).collect();
    // Check the chain - Purpose: Optional
    let (hash_chain, chain_head) = hash_chain_check(record, expected_head);
    // Gather every status - Purpose: Model and links
    let has = |word: &str| std::iter::once(&subject).chain(&links).any(|item| item.status == word);
    // Decide - Purpose: A finding outranks missing evidence
    let verdict = if has("mismatch") || !missing_required_roles.is_empty() || hash_chain == ChainStatus::Broken { Verdict::Failed } else if has("missing_evidence") { Verdict::IncompleteEvidence } else { Verdict::AllLinksVerified };
    // Return the report - Purpose: Done
    Ok(Report { schema_version: 1, tool: "training_provenance_verifier".into(), tool_version: env!("CARGO_PKG_VERSION").into(), verdict, subject, links, missing_required_roles, hash_chain, chain_head, note: HONEST_NOTE.into() })
}
