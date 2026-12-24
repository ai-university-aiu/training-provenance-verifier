// Import the question and answer types - Purpose: The seam between verdicts and files
use training_provenance_verifier::artifact_source::{ArtifactSource, CheckOutcome, CheckRequest, CheckStatus};
// Import the record types - Purpose: Build records without files
use training_provenance_verifier::record::{record_parse, Role};
// Import the verifier - Purpose: The code under test
use training_provenance_verifier::verification::{verification_run, Verdict};
// Import the error type - Purpose: The fake can fail
use training_provenance_verifier::error_model::Outcome;
// Import interior mutability - Purpose: The fake records calls
use std::cell::RefCell;

// Define the structure called Fake - Purpose: Records every question and answers from a rule
struct Fake { asked: RefCell<Vec<String>>, answer: fn(&str) -> CheckStatus }

// Implement the seam - Purpose: Stand in for real files
impl ArtifactSource for Fake {
    // Define the check - Purpose: Note the question and answer it
    fn artifact_source_check(&self, request: &CheckRequest) -> Outcome<CheckOutcome> {
        // Note the location - Purpose: The test inspects the order
        self.asked.borrow_mut().push(request.location.to_string());
        // Answer - Purpose: By location
        Ok(CheckOutcome { status: (self.answer)(request.location), computed: None, detail: String::new() })
    }
}

// Define a function called sample - Purpose: A record with three complete links and one without a location
fn sample() -> training_provenance_verifier::record::Record {
    // Name a digest - Purpose: Shared text
    let digest = format!("sha256:{}", "a".repeat(64));
    // Parse the text - Purpose: Through the public parser
    record_parse(format!(r#"{{"schema_version":1,"subject":{{"name":"m","digest":"{digest}"}},"links":[{{"role":"dataset","name":"d","digest":"{digest}","location":"d"}},{{"role":"code","name":"c","digest":"{digest}","location":"c"}},{{"role":"configuration","name":"f","digest":"{digest}","location":"f"}},{{"role":"base_model","name":"b","digest":"{digest}"}}]}}"#).as_bytes()).unwrap()
}

// Test: the questions asked - Purpose: The model first, then each link that has evidence, never one without
#[test]
// Define the test called the_verifier_asks_once_per_artifact_and_never_for_a_link_without_location - Purpose: The model first, then each link that has evidence, never one without
fn the_verifier_asks_once_per_artifact_and_never_for_a_link_without_location() {
    // Build the fake - Purpose: Everything verifies
    let fake = Fake { asked: RefCell::new(vec![]), answer: |_| CheckStatus::Verified };
    // Run - Purpose: Default roles
    let report = verification_run(&sample(), &[Role::Dataset], "model", None, &fake, &fake).unwrap();
    // Require the order - Purpose: No call for the base model
    assert_eq!(*fake.asked.borrow(), ["model", "d", "c", "f"]);
    // Require incomplete - Purpose: The link without a location is not a pass
    assert!(matches!(report.verdict, Verdict::IncompleteEvidence));
}

// Test: precedence - Purpose: A finding outranks missing evidence
#[test]
// Define the test called a_mismatch_outranks_missing_evidence - Purpose: A finding outranks missing evidence
fn a_mismatch_outranks_missing_evidence() {
    // Build the fake - Purpose: One mismatch
    let fake = Fake { asked: RefCell::new(vec![]), answer: |location| if location == "c" { CheckStatus::Mismatch } else { CheckStatus::Verified } };
    // Run - Purpose: Judge
    let report = verification_run(&sample(), &[], "model", None, &fake, &fake).unwrap();
    // Require failed - Purpose: Exit code one
    assert!(matches!(report.verdict, Verdict::Failed));
}

// Test: unreadable model - Purpose: Without the subject there is nothing to judge
#[test]
// Define the test called an_unreadable_model_ends_the_run_before_any_link - Purpose: Without the subject there is nothing to judge
fn an_unreadable_model_ends_the_run_before_any_link() {
    // Build the fake - Purpose: The model cannot be read
    let fake = Fake { asked: RefCell::new(vec![]), answer: |_| CheckStatus::MissingEvidence };
    // Require an error - Purpose: Exit code three
    assert!(verification_run(&sample(), &[], "model", None, &fake, &fake).is_err());
    // Require one question only - Purpose: Links were not read
    assert_eq!(fake.asked.borrow().len(), 1);
}

// Define the structure called FakeReader - Purpose: Records which cloud questions are asked
struct FakeReader { asked: RefCell<Vec<String>> }

// Implement the cloud seam - Purpose: Stand in for a platform
impl training_provenance_verifier::artifact_source::ObjectReader for FakeReader {
    // Define the file question - Purpose: Note it and answer with a digest of all a
    fn object_reader_file_digest(&self, location: &str) -> Result<String, String> { self.asked.borrow_mut().push(format!("file {location}")); Ok("a".repeat(64)) }
    // Define the folder question - Purpose: Note it and fail
    fn object_reader_directory_digest(&self, location: &str) -> Result<String, String> { self.asked.borrow_mut().push(format!("folder {location}")); Err("access was denied".into()) }
    // Define the read question - Purpose: Not used here
    fn object_reader_read(&self, _location: &str, _limit: u64) -> Result<Vec<u8>, String> { Err("unused".into()) }
}

// Test: cloud locations go to the reader - Purpose: Digests only, and commits are never asked of a store
#[test]
// Define the test called cloud_locations_are_sent_to_the_object_reader - Purpose: Digests only, and commits are never asked of a store
fn cloud_locations_are_sent_to_the_object_reader() {
    // Import the real source - Purpose: Its dispatch is under test
    use training_provenance_verifier::local_artifacts::LocalArtifacts;
    // Import the digest kind - Purpose: Build questions
    use training_provenance_verifier::record::DigestKind;
    // Build the fake and the source with a cloud root - Purpose: Relative locations join the root
    let (fake, expected) = (FakeReader { asked: RefCell::new(vec![]) }, "a".repeat(64));
    // Build the source - Purpose: Under test
    let source = LocalArtifacts { root: Some("s3://bucket/run/".into()), cloud: Some(&fake) };
    // Define how to ask - Purpose: Shorten the calls
    let ask = |kind, location: &str| source.artifact_source_check(&CheckRequest { role: Some(Role::Dataset), kind, expected: &expected, location });
    // Ask about a file and a folder - Purpose: One answer each
    let (file, folder) = (ask(DigestKind::Sha256, "config.yaml").unwrap(), ask(DigestKind::DirectorySha256, "gs://other/data").unwrap());
    // Require the answers - Purpose: Failure is missing evidence
    assert_eq!((file.status, folder.status), (CheckStatus::Verified, CheckStatus::MissingEvidence));
    // Require the questions - Purpose: Joined and absolute forms
    assert_eq!(*fake.asked.borrow(), ["file s3://bucket/run/config.yaml", "folder gs://other/data"]);
    // Require a commit over cloud to be a configuration error - Purpose: git needs a local copy
    assert!(ask(DigestKind::GitCommit, "gs://bucket/repository").is_err());
    // Require an error without an adapter - Purpose: The default build is local only
    assert!(LocalArtifacts { root: None, cloud: None }.artifact_source_check(&CheckRequest { role: None, kind: DigestKind::Sha256, expected: &expected, location: "s3://b/x" }).is_err());
}
