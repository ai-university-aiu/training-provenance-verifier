// Import the argument parser - Purpose: Typed options
use clap::{Parser, Subcommand, ValueEnum};
// Import the seam types - Purpose: Cloud reader and source
use crate::artifact_source::ObjectReader;
// Import the error helpers - Purpose: Exit codes and messages
use crate::error_model::{error_model_configuration, error_model_exit_code, error_model_schema, error_model_unreadable, ErrorKind, Outcome, ToolError};
// Import the location rule - Purpose: Cloud or local
use crate::location::location_is_cloud;
// Import the real source - Purpose: Files and objects
use crate::local_artifacts::LocalArtifacts;
// Import the policy reader - Purpose: Required roles
use crate::policy::{policy_default, policy_parse};
// Import the record reader - Purpose: Records
use crate::record::{record_parse, Record, Role, MAXIMUM_DOCUMENT_BYTES};
// Import the verifier - Purpose: Judge
use crate::verification::{verification_run, Verdict};
// Import reading - Purpose: Bounded reads
use std::io::{Read, Write};

// Define the constant called MAXIMUM_POLICY_BYTES - Purpose: Policies are tiny
const MAXIMUM_POLICY_BYTES: u64 = 64 * 1024;

// Define the enumeration called Format - Purpose: Two output forms
#[derive(Clone, Copy, PartialEq, ValueEnum)]
// List them - Purpose: For people and for programs
enum Format { Text, Json }

// Define the structure called Arguments - Purpose: The whole command line
#[derive(Parser)]
// Describe the program - Purpose: Help text
#[command(name = "training_provenance_verifier", version, about = "Checks every link of a model's provenance record against the thing it names.", rename_all = "snake_case")]
// List the fields - Purpose: One command
struct Arguments {
    // Mark the command choice - Purpose: Exactly one
    #[command(subcommand)]
    // Field for the command - Purpose: What to do
    command: Action,
}

// Define the enumeration called Action - Purpose: The four commands
#[derive(Subcommand)]
// Name them in snake case - Purpose: As the Specification writes them
#[command(rename_all = "snake_case")]
// List them - Purpose: With their options
enum Action {
    // Set the naming and help of the next command - Purpose: Re-check every link and give a verdict
    #[command(rename_all = "snake_case", about = "Re-check every link and give a verdict")]
    // The verify command - Purpose: The main job
    Verify { #[arg(long)] model: String, #[arg(long)] record: String, #[arg(long)] root: Option<String>, #[arg(long)] policy: Option<String>, #[arg(long, value_enum, default_value = "text")] format: Format, #[arg(long)] expected_chain_head: Option<String> },
    // Set the naming and help of the next command - Purpose: List what would be checked without reading any artifact
    #[command(rename_all = "snake_case", about = "List what would be checked without reading any artifact")]
    // The explain command - Purpose: Read an unknown record safely
    Explain { #[arg(long)] record: String },
    // Set the naming and help of the next command - Purpose: Check the record and policy documents only
    #[command(rename_all = "snake_case", about = "Check the record and policy documents only")]
    // The check_schema command - Purpose: Fail early in a build job
    CheckSchema { #[arg(long)] record: String, #[arg(long)] policy: Option<String> },
    // Set the naming and help of the next command - Purpose: Print the digest of a file or folder, to help write a record
    #[command(rename_all = "snake_case", about = "Print the digest of a file or folder, to help write a record")]
    // The fingerprint command - Purpose: Write records without other tools
    Fingerprint { #[arg(long)] location: String },
}

// Define a function called command_line_cloud - Purpose: The cloud reader when the feature is built
#[cfg(feature = "cloud_storage")]
// Define the version with the feature - Purpose: Standard credential search per platform
fn command_line_cloud() -> Outcome<Option<Box<dyn ObjectReader>>> { Ok(Some(Box::new(crate::cloud_storage::CloudStorage::cloud_storage_from_environment()?))) }

// Define a function called command_line_cloud without the feature - Purpose: No cloud code in the default build
#[cfg(not(feature = "cloud_storage"))]
// Define the version without the feature - Purpose: Nothing to offer
fn command_line_cloud() -> Outcome<Option<Box<dyn ObjectReader>>> { Ok(None) }

// Define a function called command_line_read with a location, a limit and the reader - Purpose: Read a small document from disk or cloud
fn command_line_read(location: &str, limit: u64, cloud: Option<&dyn ObjectReader>) -> Outcome<Vec<u8>> {
    // Conditional block: cloud documents - Purpose: Through the adapter
    if location_is_cloud(location) {
        // Require the adapter - Purpose: The default build is local only
        let cloud = cloud.ok_or_else(|| error_model_configuration("cloud locations need a build with the feature cloud_storage"))?;
        // Read it - Purpose: With the limit
        return cloud.object_reader_read(location, limit).map_err(|reason| error_model_unreadable(format!("cannot read {location}: {reason}")));
    }
    // Build the read error - Purpose: One message
    let unreadable = || error_model_unreadable(format!("cannot read {location}"));
    // Conditional block: only ordinary files - Purpose: A pipe could block forever
    if !std::fs::metadata(location).map_err(|_| unreadable())?.is_file() { return Err(unreadable()); }
    // Start the buffer - Purpose: Bounded read
    let mut bytes = Vec::new();
    // Read one byte past the limit at most - Purpose: To notice an oversize file
    std::fs::File::open(location).map_err(|_| unreadable())?.take(limit + 1).read_to_end(&mut bytes).map_err(|_| unreadable())?;
    // Conditional block: too large - Purpose: A refused document
    if bytes.len() as u64 > limit { return Err(error_model_schema(format!("{location} is larger than the limit of {limit} bytes"))); }
    // Return the bytes - Purpose: Done
    Ok(bytes)
}

// Define a function called command_line_documents with the record and policy locations - Purpose: Read and check both
fn command_line_documents(record: &str, policy: Option<&str>, cloud: Option<&dyn ObjectReader>) -> Outcome<(Record, Vec<Role>)> {
    // Read the record - Purpose: Required
    let parsed = record_parse(&command_line_read(record, MAXIMUM_DOCUMENT_BYTES, cloud)?)?;
    // Read the policy - Purpose: Or take the default
    let roles = match policy { Some(path) => policy_parse(&command_line_read(path, MAXIMUM_POLICY_BYTES, cloud)?)?, None => policy_default() };
    // Return both - Purpose: Done
    Ok((parsed, roles))
}

// Define a function called command_line_execute with an action - Purpose: Produce the output text and exit code
fn command_line_execute(action: Action) -> Outcome<(String, i32)> {
    // Conditional block: choose by command - Purpose: Four commands
    match action {
        // Arm for verify - Purpose: The main job
        Action::Verify { model, record, root, policy, format, expected_chain_head } => {
            // Open the cloud reader - Purpose: Nothing is contacted until used
            let cloud = command_line_cloud()?;
            // Read the documents - Purpose: Before any artifact
            let (parsed, roles) = command_line_documents(&record, policy.as_deref(), cloud.as_deref())?;
            // Choose the root - Purpose: By default the folder holding the record
            let root = root.unwrap_or_else(|| if location_is_cloud(&record) { record.rsplit_once('/').map_or(record.clone(), |(folder, _)| folder.to_string()) } else { std::path::Path::new(&record).parent().filter(|folder| !folder.as_os_str().is_empty()).map_or(".".into(), |folder| folder.display().to_string()) });
            // Conditional block: the root must exist - Purpose: A wrong setting, not missing evidence
            if !location_is_cloud(&root) && !std::path::Path::new(&root).is_dir() { return Err(error_model_configuration(format!("the root {root} is not a folder"))); }
            // Build the two sources - Purpose: The model is named by the person and is not confined
            let (model_source, link_source) = (LocalArtifacts { root: None, cloud: cloud.as_deref() }, LocalArtifacts { root: Some(root), cloud: cloud.as_deref() });
            // Judge - Purpose: The core
            let report = verification_run(&parsed, &roles, &model, expected_chain_head.as_deref(), &model_source, &link_source)?;
            // Choose the exit code - Purpose: The published codes
            let code = match report.verdict { Verdict::AllLinksVerified => 0, Verdict::Failed => 1, Verdict::IncompleteEvidence => 3 };
            // Render - Purpose: As asked
            Ok((if format == Format::Json { crate::report_writer::report_writer_json(&report) } else { crate::report_writer::report_writer_text(&report) }, code))
        }
        // Arm for explain - Purpose: Documents only
        Action::Explain { record } => {
            // Read the record - Purpose: No artifact is touched
            let (parsed, _) = command_line_documents(&record, None, command_line_cloud()?.as_deref())?;
            // Name the model - Purpose: First line
            let mut text = format!("subject {}: expects {}\n", parsed.subject.name, parsed.subject.digest);
            // Add every link - Purpose: What would be read and compared
            text.extend(parsed.links.iter().map(|link| format!("{} {}: would check {} against {}\n", link.role.name(), link.name, link.location.as_deref().unwrap_or("(no location)"), link.digest.as_deref().unwrap_or("(no digest)"))));
            // Return the text - Purpose: Success
            Ok((text, 0))
        }
        // Arm for check_schema - Purpose: Documents only
        Action::CheckSchema { record, policy } => {
            // Read and check - Purpose: Errors carry exit code two
            let (parsed, _) = command_line_documents(&record, policy.as_deref(), command_line_cloud()?.as_deref())?;
            // Say so - Purpose: Success
            Ok((format!("the record is valid: {} links\n", parsed.links.len()), 0))
        }
        // Arm for fingerprint - Purpose: Digest of a file or folder
        Action::Fingerprint { location } => {
            // Conditional block: cloud locations - Purpose: Object first, then folder
            let digest = if location_is_cloud(&location) {
                // Require the adapter - Purpose: The default build is local only
                let cloud = command_line_cloud()?.ok_or_else(|| error_model_configuration("cloud locations need a build with the feature cloud_storage"))?;
                // Try an object and then a folder - Purpose: The address does not say which
                cloud.object_reader_file_digest(&location).map(|hex| format!("sha256:{hex}")).or_else(|_| cloud.object_reader_directory_digest(&location).map(|hex| format!("directory_sha256:{hex}")))
            } else {
                // Choose by what is there - Purpose: Folder or file
                let path = std::path::Path::new(&location);
                // Compute it - Purpose: The same rules as verify
                if path.is_dir() { crate::directory_digest::directory_digest_compute(path, path).map(|hex| format!("directory_sha256:{hex}")) } else { crate::directory_digest::file_digest_compute(path).map(|hex| format!("sha256:{hex}")) }
            };
            // Return the digest - Purpose: Or an unreadable input
            digest.map(|text| (format!("{text}\n"), 0)).map_err(|reason| error_model_unreadable(format!("cannot fingerprint {location}: {reason}")))
        }
    }
}

// Define a function called command_line_error with an error and the wish for JSON - Purpose: One error form per format
fn command_line_error(error: &ToolError, json: bool) -> String {
    // Spell the kind - Purpose: Stable words
    let kind = match error.kind { ErrorKind::Configuration => "configuration", ErrorKind::Schema => "schema", ErrorKind::Unreadable => "unreadable_input", ErrorKind::Internal => "internal" };
    // Render - Purpose: As asked
    if json { serde_json::json!({"error": {"kind": kind, "message": error.message}}).to_string() } else { format!("error ({kind}): {}", error.message) }
}

// Define a function called command_line_run with the arguments - Purpose: The program, returning its exit code
pub fn command_line_run(arguments: Vec<std::ffi::OsString>) -> i32 {
    // Parse - Purpose: A usage error is a configuration error
    let parsed = match Arguments::try_parse_from(arguments) {
        // Arm for a good command line - Purpose: Continue
        Ok(parsed) => parsed,
        // Arm for help, version and mistakes - Purpose: Help is success and a mistake is exit code two
        Err(error) => { let _ = error.print(); return if error.use_stderr() { 2 } else { 0 }; }
    };
    // Note whether JSON was asked for - Purpose: Errors follow the format
    let json = matches!(parsed.command, Action::Verify { format: Format::Json, .. });
    // Run the command - Purpose: Output and code
    match command_line_execute(parsed.command) {
        // Arm for success - Purpose: Print the output; a closed pipe is not a crash
        Ok((text, code)) => { if std::io::stdout().write_all(text.as_bytes()).is_ok() { code } else { 4 } }
        // Arm for failure - Purpose: Print the error to the error stream
        Err(error) => { eprintln!("{}", command_line_error(&error, json)); error_model_exit_code(error.kind) }
    }
}
