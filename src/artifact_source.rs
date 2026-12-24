// Import the error type - Purpose: Configuration problems end the run
use crate::error_model::Outcome;
// Import the role and digest kind - Purpose: Part of every question
use crate::record::{DigestKind, Role};

// Define the enumeration called CheckStatus - Purpose: The only three answers about a link
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// List the answers - Purpose: Missing is never the same as verified
pub enum CheckStatus { Verified, Mismatch, MissingEvidence }

// Define the structure called CheckRequest - Purpose: One question about one artifact
pub struct CheckRequest<'a> { pub role: Option<Role>, pub kind: DigestKind, pub expected: &'a str, pub location: &'a str }

// Define the structure called CheckOutcome - Purpose: One answer with its reason
#[derive(Debug, Clone)]
// List the fields - Purpose: The computed value lets a person compare
pub struct CheckOutcome { pub status: CheckStatus, pub computed: Option<String>, pub detail: String }

// Define the trait called ArtifactSource - Purpose: The seam between verdict rules and files
pub trait ArtifactSource {
    // Declare the check - Purpose: Answer one question
    fn artifact_source_check(&self, request: &CheckRequest) -> Outcome<CheckOutcome>;
}

// Define the trait called ObjectReader - Purpose: The seam between local checks and cloud storage
pub trait ObjectReader {
    // Declare hashing one object - Purpose: The hexadecimal SHA-256 or a plain reason
    fn object_reader_file_digest(&self, location: &str) -> Result<String, String>;
    // Declare hashing a folder of objects - Purpose: The same listing rule as local folders
    fn object_reader_directory_digest(&self, location: &str) -> Result<String, String>;
    // Declare reading a small document - Purpose: Records and policies with a size limit
    fn object_reader_read(&self, location: &str, limit: u64) -> Result<Vec<u8>, String>;
}
