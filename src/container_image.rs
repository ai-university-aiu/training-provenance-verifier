// Import the answer types - Purpose: One outcome per image
use crate::artifact_source::{CheckOutcome, CheckStatus};
// Import the digests - Purpose: Blobs are files named by their SHA-256
use crate::directory_digest::file_digest_compute;
// Import confinement - Purpose: Blobs must stay inside the layout
use crate::location::location_resolve_local;
// Import the strict reader - Purpose: Manifests are untrusted JSON
use crate::strict_json::strict_json_parse;
// Import path types - Purpose: The layout folder
use std::path::Path;

// Define the constant called MAXIMUM_BLOBS - Purpose: Bound the work one image can demand
const MAXIMUM_BLOBS: usize = 10_000;
// Define the constant called MAXIMUM_MANIFEST_BYTES - Purpose: Manifests are small
const MAXIMUM_MANIFEST_BYTES: u64 = 4 * 1024 * 1024;

// Define a function called container_image_outcome with a status and a text - Purpose: Shorten the answers
fn container_image_outcome(status: CheckStatus, detail: String, computed: Option<String>) -> CheckOutcome { CheckOutcome { status, computed, detail } }

// Define a function called container_image_named with a manifest or index - Purpose: List the digests it names and whether each is itself a manifest
fn container_image_named(bytes: &[u8]) -> Result<Vec<(String, bool)>, String> {
    // Parse the text - Purpose: Refuse repeated keys
    let document = strict_json_parse(bytes).map_err(|_| "a manifest is not readable JSON")?;
    // Find the two shapes - Purpose: An index lists manifests and a manifest lists a configuration and layers
    let (index, layers) = (document["manifests"].as_array(), document["layers"].as_array());
    // Conditional block: neither shape - Purpose: Not an image
    if document["schemaVersion"] != 2 || (index.is_none() && layers.is_none()) { return Err("the file is not an image manifest or index".into()); }
    // Gather the descriptors - Purpose: Manifests are followed, other blobs are only hashed
    let descriptors = index.into_iter().flatten().map(|item| (item, true)).chain(layers.into_iter().flatten().map(|item| (item, false))).chain(layers.map(|_| (&document["config"], false)));
    // Read each digest - Purpose: Only the sha256 form is supported
    descriptors.map(|(item, follow)| item["digest"].as_str().and_then(|text| text.strip_prefix("sha256:")).filter(|hex| hex.len() == 64 && hex.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))).map(|hex| (hex.to_string(), follow)).ok_or_else(|| "a manifest names a blob without a sha256 digest".to_string())).collect()
}

// Define a function called container_image_read_small with a path - Purpose: Read a manifest with a size limit
fn container_image_read_small(path: &Path) -> Result<Vec<u8>, String> {
    // Conditional block: too large - Purpose: Bound memory
    if std::fs::metadata(path).map_err(|_| "a manifest cannot be read")?.len() > MAXIMUM_MANIFEST_BYTES { return Err("a manifest is too large".into()); }
    // Read it - Purpose: Whole and small
    std::fs::read(path).map_err(|_| "a manifest cannot be read".into())
}

// Define a function called container_image_verify_file with a manifest file and a digest - Purpose: The image digest is the hash of the manifest bytes
pub fn container_image_verify_file(path: &Path, expected: &str) -> CheckOutcome {
    // Hash the file - Purpose: Recompute the digest
    let computed = match file_digest_compute(path) { Ok(digest) => digest, Err(detail) => return container_image_outcome(CheckStatus::MissingEvidence, detail, None) };
    // Conditional block: wrong digest - Purpose: A finding
    if computed != expected { return container_image_outcome(CheckStatus::Mismatch, "the manifest digest differs".into(), Some(format!("sha256:{computed}"))); }
    // Conditional block: the matching file must be a manifest - Purpose: Any other file is not evidence about an image
    if let Err(detail) = container_image_read_small(path).and_then(|bytes| container_image_named(&bytes)) { return container_image_outcome(CheckStatus::MissingEvidence, detail, None); }
    // Return success - Purpose: The manifest matches, its blobs were not supplied
    container_image_outcome(CheckStatus::Verified, "manifest file re-hashed; blobs not checked".into(), Some(format!("sha256:{computed}")))
}

// Define a function called container_image_verify_layout with a layout folder and a digest - Purpose: Re-hash the manifest and every blob it names
pub fn container_image_verify_layout(layout: &Path, expected: &str) -> CheckOutcome {
    // Conditional block: require the marker file - Purpose: Only the standard layout is read
    if !layout.join("oci-layout").is_file() { return container_image_outcome(CheckStatus::MissingEvidence, "the folder is not an image layout".into(), None); }
    // Start the work list - Purpose: The named manifest first
    let (mut pending, mut seen) = (vec![(expected.to_string(), true)], std::collections::HashSet::new());
    // Loop block: visit every blob once - Purpose: Until none is left
    while let Some((hex, follow)) = pending.pop() {
        // Conditional block: skip repeats - Purpose: Shared layers
        if !seen.insert((hex.clone(), follow)) { continue; }
        // Conditional block: bound the count - Purpose: Limit the work
        if seen.len() > MAXIMUM_BLOBS { return container_image_outcome(CheckStatus::MissingEvidence, "the image names too many blobs".into(), None); }
        // Find and hash the blob - Purpose: Confined to the layout
        let found = location_resolve_local(layout, &format!("blobs/sha256/{hex}")).and_then(|path| file_digest_compute(&path).map(|digest| (path, digest)));
        // Conditional block: absent blob - Purpose: Missing evidence
        let (path, digest) = match found { Ok(pair) => pair, Err(detail) => return container_image_outcome(CheckStatus::MissingEvidence, format!("blob sha256:{hex}: {detail}"), None) };
        // Conditional block: wrong content - Purpose: A finding
        if digest != hex { return container_image_outcome(CheckStatus::Mismatch, format!("blob sha256:{hex} does not match its name"), Some(format!("sha256:{digest}"))); }
        // Conditional block: follow manifests - Purpose: Add what they name
        if follow {
            // Read what it names - Purpose: An unreadable manifest is missing evidence
            match container_image_read_small(&path).and_then(|bytes| container_image_named(&bytes)) { Ok(named) => pending.extend(named), Err(detail) => return container_image_outcome(CheckStatus::MissingEvidence, detail, None) }
        }
    }
    // Return success - Purpose: Every blob holds
    container_image_outcome(CheckStatus::Verified, format!("{} image blobs re-hashed", seen.len()), Some(format!("sha256:{expected}")))
}
