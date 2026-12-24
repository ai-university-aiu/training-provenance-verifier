// Import the seam types - Purpose: This is the real artifact source
use crate::artifact_source::{ArtifactSource, CheckOutcome, CheckRequest, CheckStatus, ObjectReader};
// Import the image checks - Purpose: Container links
use crate::container_image::{container_image_verify_file, container_image_verify_layout};
// Import the digests - Purpose: Files and folders
use crate::directory_digest::{directory_digest_compute, file_digest_compute};
// Import the error helper - Purpose: Cloud settings can be wrong
use crate::error_model::{error_model_configuration, Outcome};
// Import the git check - Purpose: Commit links
use crate::git_objects::git_objects_verify;
// Import the location rules - Purpose: Confinement and cloud forms
use crate::location::{location_is_cloud, location_resolve_local};
// Import the record types - Purpose: Choose the check
use crate::record::{DigestKind, Role};
// Import path types - Purpose: The root
use std::path::{Path, PathBuf};

// Define the structure called LocalArtifacts - Purpose: Local files, with cloud objects through the optional reader
pub struct LocalArtifacts<'a> { pub root: Option<String>, pub cloud: Option<&'a dyn ObjectReader> }

// Define a function called local_artifacts_answer with a computed digest result - Purpose: Compare and describe
fn local_artifacts_answer(result: Result<String, String>, form: &str, expected: &str) -> CheckOutcome {
    // Conditional block: choose by result - Purpose: Three answers
    match result {
        // Arm for a match - Purpose: Verified
        Ok(digest) if digest == expected => CheckOutcome { status: CheckStatus::Verified, computed: Some(format!("{form}:{digest}")), detail: "re-hashed".into() },
        // Arm for a difference - Purpose: A finding
        Ok(digest) => CheckOutcome { status: CheckStatus::Mismatch, computed: Some(format!("{form}:{digest}")), detail: "the computed digest differs".into() },
        // Arm for a failure - Purpose: Missing evidence
        Err(detail) => CheckOutcome { status: CheckStatus::MissingEvidence, computed: None, detail },
    }
}

// Implement the source - Purpose: Answer each question from real content
impl ArtifactSource for LocalArtifacts<'_> {
    // Define the check - Purpose: Choose by location family and digest kind
    fn artifact_source_check(&self, request: &CheckRequest) -> Outcome<CheckOutcome> {
        // Join a cloud root - Purpose: Relative locations may sit under a cloud folder
        let location = match &self.root { Some(root) if location_is_cloud(root) && !location_is_cloud(request.location) => format!("{}/{}", root.trim_end_matches('/'), request.location), _ => request.location.to_string() };
        // Conditional block: cloud locations - Purpose: Digests only
        if location_is_cloud(&location) {
            // Conditional block: commits need a local copy - Purpose: git reads local folders only
            if request.kind == DigestKind::GitCommit { return Err(error_model_configuration("a git_commit link needs a local repository; copy it down first")); }
            // Require the adapter - Purpose: The default build is local only
            let Some(cloud) = self.cloud else { return Err(error_model_configuration("cloud locations need a build with the feature cloud_storage")) };
            // Answer from the store - Purpose: Same digest rules
            return Ok(match request.kind { DigestKind::Sha256 => local_artifacts_answer(cloud.object_reader_file_digest(&location), "sha256", request.expected), _ => local_artifacts_answer(cloud.object_reader_directory_digest(&location), "directory_sha256", request.expected) });
        }
        // Resolve the path - Purpose: Confined when there is a root, free for the model given on the command line
        let resolved = match &self.root { Some(root) => location_resolve_local(Path::new(root), &location), None => Ok(PathBuf::from(&location)) };
        // Conditional block: refused or absent - Purpose: Missing evidence
        let path = match resolved { Ok(path) => path, Err(detail) => return Ok(CheckOutcome { status: CheckStatus::MissingEvidence, computed: None, detail }) };
        // Choose the check - Purpose: By kind and role
        Ok(match request.kind {
            // Arm for commits - Purpose: Ask git and re-hash
            DigestKind::GitCommit => git_objects_verify(&path, request.expected),
            // Arm for image layout folders - Purpose: Check every blob
            DigestKind::Sha256 if request.role == Some(Role::Container) && path.is_dir() => container_image_verify_layout(&path, request.expected),
            // Arm for manifest files - Purpose: Hash the manifest
            DigestKind::Sha256 if request.role == Some(Role::Container) => container_image_verify_file(&path, request.expected),
            // Arm for files - Purpose: Stream and hash
            DigestKind::Sha256 => local_artifacts_answer(file_digest_compute(&path), "sha256", request.expected),
            // Arm for folders - Purpose: Listing digest
            DigestKind::DirectorySha256 => local_artifacts_answer(directory_digest_compute(&path, self.root.as_deref().map_or(path.as_path(), Path::new)), "directory_sha256", request.expected),
        })
    }
}
