// Import the report types - Purpose: What is rendered
use crate::verification::{ItemReport, Report, Verdict};

// Define a function called report_writer_json with a report - Purpose: The machine form
pub fn report_writer_json(report: &Report) -> String { format!("{}\n", serde_json::to_string_pretty(report).unwrap_or_default()) }

// Define a function called report_writer_line with an item - Purpose: One plain line per checked thing
fn report_writer_line(item: &ItemReport) -> String {
    // Show the computed value only when it differs - Purpose: Help the person compare
    let computed = item.computed_digest.as_ref().filter(|_| item.status == "mismatch").map(|digest| format!(" (computed {digest})")).unwrap_or_default();
    // Build the line - Purpose: Role, name, status, reason
    format!("{} {}: {} - {}{computed}\n", item.role, item.name, item.status, item.detail)
}

// Define a function called report_writer_text with a report - Purpose: The form for people
pub fn report_writer_text(report: &Report) -> String {
    // Spell the verdict - Purpose: Report words
    let verdict = match report.verdict { Verdict::AllLinksVerified => "all_links_verified", Verdict::Failed => "failed", Verdict::IncompleteEvidence => "incomplete_evidence" };
    // Start with the verdict and the model - Purpose: The most important first
    let mut text = format!("verdict: {verdict}\n{}", report_writer_line(&report.subject));
    // Add every link - Purpose: Record order
    text.extend(report.links.iter().map(report_writer_line));
    // Add missing roles - Purpose: Each named
    text.extend(report.missing_required_roles.iter().map(|role| format!("missing required role: {}\n", role.name())));
    // Add the chain - Purpose: With its head when intact
    text.push_str(&format!("hash chain: {}\n", match (&report.hash_chain, &report.chain_head) { (crate::hash_chain::ChainStatus::Intact, Some(head)) => format!("intact, head {head}"), (crate::hash_chain::ChainStatus::Broken, _) => "broken".into(), _ => "absent".into() }));
    // Add the limit - Purpose: Never oversell a pass
    text.push_str(&format!("note: {}\n", report.note));
    // Return the text - Purpose: Done
    text
}
