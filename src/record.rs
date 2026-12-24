// Import the error helpers - Purpose: Every bad record is a schema error
use crate::error_model::{error_model_schema, Outcome};
// Import the strict reader - Purpose: Refuse repeated keys
use crate::strict_json::strict_json_parse;
// Import the JSON value - Purpose: Read the in-toto forms
use serde_json::Value;

// Define the constant called MAXIMUM_DOCUMENT_BYTES - Purpose: Records are small
pub const MAXIMUM_DOCUMENT_BYTES: u64 = 4 * 1024 * 1024;
// Define the constant called MAXIMUM_LINKS - Purpose: Bound the work one record can demand
const MAXIMUM_LINKS: usize = 10_000;
// Define the constant called OUR_PREDICATE - Purpose: The in-toto predicate type that carries plain links
const OUR_PREDICATE: &str = "https://github.com/ai-university-aiu/training-provenance-verifier/predicate/v1";

// Define the enumeration called Role - Purpose: What a link claims
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
// Write the names in snake case - Purpose: As the record spells them
#[serde(rename_all = "snake_case")]
// List the roles - Purpose: Five kinds of input
pub enum Role { Dataset, Code, Configuration, Container, BaseModel }

// Implement the name - Purpose: Reports and chains spell roles the same way
impl Role {
    // Define a function called name - Purpose: The record spelling
    pub fn name(self) -> &'static str { match self { Role::Dataset => "dataset", Role::Code => "code", Role::Configuration => "configuration", Role::Container => "container", Role::BaseModel => "base_model" } }
}

// Define the enumeration called DigestKind - Purpose: How a digest is computed
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// List the kinds - Purpose: File, folder or commit
pub enum DigestKind { Sha256, DirectorySha256, GitCommit }

// Define a function called record_parse_digest with a text - Purpose: Split and check a digest
pub fn record_parse_digest(text: &str) -> Option<(DigestKind, &str)> {
    // Split at the colon - Purpose: Form and value
    let (form, value) = text.split_once(':')?;
    // Name the form - Purpose: Only three exist
    let kind = match form { "sha256" => DigestKind::Sha256, "directory_sha256" => DigestKind::DirectorySha256, "git_commit" => DigestKind::GitCommit, _ => return None };
    // Check the value - Purpose: Lowercase hexadecimal of the right length
    let good = value.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)) && (value.len() == 64 || (kind == DigestKind::GitCommit && value.len() == 40));
    // Return both - Purpose: Only when good
    good.then_some((kind, value))
}

// Define the structure called Subject - Purpose: The model
#[derive(Debug, Clone, serde::Deserialize)]
// Refuse unknown fields - Purpose: A misspelled field must not be ignored
#[serde(deny_unknown_fields)]
// List the fields - Purpose: Name and digest
pub struct Subject { pub name: String, pub digest: String }

// Define the structure called Link - Purpose: One claim
#[derive(Debug, Clone, serde::Deserialize)]
// Refuse unknown fields - Purpose: A misspelled field must not be ignored
#[serde(deny_unknown_fields)]
// List the fields - Purpose: Digest and location may be absent, which is missing evidence
pub struct Link { pub role: Role, pub name: String, pub digest: Option<String>, pub location: Option<String>, pub chain_sha256: Option<String> }

// Define the structure called Record - Purpose: A whole provenance record
#[derive(Debug, Clone, serde::Deserialize)]
// Refuse unknown fields - Purpose: A misspelled field must not be ignored
#[serde(deny_unknown_fields)]
// List the fields - Purpose: The plain form
pub struct Record { pub schema_version: u64, pub subject: Subject, pub links: Vec<Link> }

// Define a function called record_check_digest with a role and a text - Purpose: Each role accepts only fitting digest forms
fn record_check_digest(role: Option<Role>, text: &str) -> Outcome<()> {
    // Read the digest - Purpose: A malformed one is a schema error
    let (kind, _) = record_parse_digest(text).ok_or_else(|| error_model_schema(format!("the digest {text:?} is not sha256:, directory_sha256: or git_commit: with lowercase hexadecimal")))?;
    // Decide whether it fits - Purpose: The table in the Specification
    let fits = match role { Some(Role::Code) => true, Some(Role::Configuration | Role::Container) => kind == DigestKind::Sha256, _ => kind != DigestKind::GitCommit };
    // Conditional block: refuse a misfit - Purpose: A commit is not a dataset
    if fits { Ok(()) } else { Err(error_model_schema(format!("the digest {text:?} does not fit the role {}", role.map_or("subject", Role::name)))) }
}

// Define a function called record_check with a record - Purpose: Rules that hold for every input form
fn record_check(record: Record) -> Outcome<Record> {
    // Conditional block: version and size - Purpose: Only version 1 and a bounded list
    if record.schema_version != 1 || record.links.len() > MAXIMUM_LINKS { return Err(error_model_schema("schema_version must be 1 and there may be at most 10000 links")); }
    // Check the subject digest - Purpose: The model
    record_check_digest(None, &record.subject.digest)?;
    // Loop block: check every link - Purpose: Digests and printable text
    for link in &record.links {
        // Check a present digest - Purpose: Absent is allowed and reported later
        if let Some(digest) = &link.digest { record_check_digest(Some(link.role), digest)?; }
        // Conditional block: refuse control characters - Purpose: A name must not forge report lines
        if [Some(&link.name), link.location.as_ref()].into_iter().flatten().any(|text| text.chars().any(char::is_control)) { return Err(error_model_schema("a link name or location holds a control character")); }
    }
    // Conditional block: the subject name too - Purpose: Same reason
    if record.subject.name.chars().any(char::is_control) { return Err(error_model_schema("the subject name holds a control character")); }
    // Return the record - Purpose: Accepted
    Ok(record)
}

// Define a function called record_from_dependency with one resolved dependency - Purpose: Turn a build provenance entry into a link
fn record_from_dependency(entry: &Value) -> Outcome<Link> {
    // Read the digests - Purpose: A file hash or a commit
    let (file, commit) = (entry["digest"]["sha256"].as_str(), entry["digest"]["gitCommit"].as_str());
    // Read the location - Purpose: The uri of the entry
    let location = entry["uri"].as_str().map(String::from);
    // Read the role - Purpose: The annotation, or code for a commit
    let role = match entry["annotations"]["role"].as_str() {
        // Arm for a labelled entry - Purpose: One of the five names
        Some(name) => serde_json::from_value(Value::from(name)).map_err(|_| error_model_schema(format!("unknown role {name:?}")))?,
        // Arm for an unlabelled commit - Purpose: A commit is code
        None if commit.is_some() => Role::Code,
        // Arm for anything else - Purpose: Never guess
        None => return Err(error_model_schema("a resolved dependency needs annotations.role unless it has a gitCommit digest")),
    };
    // Choose the digest text - Purpose: Prefer the commit for code
    let digest = commit.map(|value| format!("git_commit:{value}")).or_else(|| file.map(|value| format!("sha256:{value}"))).or_else(|| entry["digest"]["directory_sha256"].as_str().map(|value| format!("directory_sha256:{value}")));
    // Return the link - Purpose: Name falls back to the location
    Ok(Link { role, name: entry["name"].as_str().map(String::from).or_else(|| location.clone()).unwrap_or_default(), digest, location, chain_sha256: None })
}

// Define a function called record_from_statement with an in-toto statement - Purpose: Read the two supported predicate types
fn record_from_statement(document: &Value) -> Outcome<Record> {
    // Require exactly one subject - Purpose: One model per record
    let Some([subject]) = document["subject"].as_array().map(Vec::as_slice) else { return Err(error_model_schema("the statement needs exactly one subject")) };
    // Read the subject digest - Purpose: File or folder form
    let digest = subject["digest"]["sha256"].as_str().map(|value| format!("sha256:{value}")).or_else(|| subject["digest"]["directory_sha256"].as_str().map(|value| format!("directory_sha256:{value}"))).ok_or_else(|| error_model_schema("the subject needs a sha256 digest"))?;
    // Read the links - Purpose: By predicate type
    let links: Vec<Link> = match document["predicateType"].as_str() {
        // Arm for our predicate - Purpose: Plain links
        Some(OUR_PREDICATE) => serde_json::from_value(document["predicate"]["links"].clone()).map_err(|error| error_model_schema(format!("predicate.links: {error}")))?,
        // Arm for build provenance - Purpose: Resolved dependencies
        Some("https://slsa.dev/provenance/v1") => document["predicate"]["buildDefinition"]["resolvedDependencies"].as_array().ok_or_else(|| error_model_schema("predicate.buildDefinition.resolvedDependencies is missing"))?.iter().map(record_from_dependency).collect::<Outcome<_>>()?,
        // Arm for anything else - Purpose: Say what is read
        _ => return Err(error_model_schema("the predicateType is not one this tool reads")),
    };
    // Return the record - Purpose: The common shape
    Ok(Record { schema_version: 1, subject: Subject { name: subject["name"].as_str().unwrap_or_default().to_string(), digest }, links })
}

// Define a function called record_parse with bytes - Purpose: Read a record in any supported form
pub fn record_parse(bytes: &[u8]) -> Outcome<Record> {
    // Parse strictly - Purpose: Refuse repeats
    let document = strict_json_parse(bytes).map_err(|error| error_model_schema(format!("the record is not acceptable JSON: {error}")))?;
    // Conditional block: a signed envelope - Purpose: Signatures are another tool's job
    if document.get("payloadType").is_some() { return Err(error_model_schema("this is a signed envelope; verify its signature with a signing tool and give the statement inside it")); }
    // Choose the form - Purpose: in-toto statements name their type
    let record = match document["_type"].as_str() {
        // Arm for in-toto - Purpose: Version 1 statements
        Some("https://in-toto.io/Statement/v1") => record_from_statement(&document)?,
        // Arm for the plain form - Purpose: No _type field
        _ => serde_json::from_value(document).map_err(|error| error_model_schema(format!("the record does not fit the schema: {error}")))?,
    };
    // Apply the shared rules - Purpose: Same checks for all forms
    record_check(record)
}
