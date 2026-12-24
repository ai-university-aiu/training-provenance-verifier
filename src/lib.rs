//! Checks every link of a model's provenance record against the thing the link names.
// Declare the error model - Purpose: Exit codes
pub mod error_model;
// Declare the strict JSON reader - Purpose: Repeated keys are refused
pub mod strict_json;
// Declare the location rules - Purpose: Local confinement and cloud address forms
pub mod location;
// Declare the seam - Purpose: Checks can be faked
pub mod artifact_source;
// Declare the record reader - Purpose: Plain and in-toto forms
pub mod record;
// Declare the policy reader - Purpose: Required roles
pub mod policy;
// Declare the hash chain - Purpose: Optional chain check
pub mod hash_chain;
// Declare the verifier - Purpose: Verdict rules
pub mod verification;
// Declare the digests - Purpose: Files and folders
pub mod directory_digest;
// Declare the git check - Purpose: Commits and their files
pub mod git_objects;
// Declare the image check - Purpose: Manifests and blobs
pub mod container_image;
// Declare the real artifact source - Purpose: Local files and cloud objects
pub mod local_artifacts;
// Declare the report writer - Purpose: Text and JSON
pub mod report_writer;
// Declare the command line - Purpose: The program's commands
pub mod command_line;
// Build the cloud adapter only on request - Purpose: The default build is local only
#[cfg(feature = "cloud_storage")]
// Declare the cloud adapter - Purpose: Three platforms
pub mod cloud_storage;
