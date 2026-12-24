// Allow helpers that one test file does not use - Purpose: Each test file is compiled on its own
#![allow(dead_code)]
// Import path types - Purpose: Helpers build folders
use std::path::{Path, PathBuf};
// Import the process runner - Purpose: Run git and the program
use std::process::Command;
// Import the hash trait and type - Purpose: Compute expected digests independently of the code under test
use sha2::{Digest, Sha256};

// Define a function called scratch with a name - Purpose: Give each test its own empty folder
pub fn scratch(name: &str) -> PathBuf {
    // Build the folder path - Purpose: Keep it under the build folder, unique per process
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}_{}", std::process::id()));
    // Remove an old copy - Purpose: Start empty
    let _ = std::fs::remove_dir_all(&folder);
    // Create it - Purpose: Ready for files
    std::fs::create_dir_all(&folder).unwrap();
    // Return the folder - Purpose: Hand it to the test
    folder
}

// Define a function called put with a folder, a name and bytes - Purpose: Write one file, making parents
pub fn put(folder: &Path, name: &str, bytes: &[u8]) {
    // Build the path - Purpose: Name inside the folder
    let path = folder.join(name);
    // Make the parents - Purpose: Nested names are allowed
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    // Write the bytes - Purpose: The artifact now exists
    std::fs::write(path, bytes).unwrap();
}

// Define a function called hex_sha256 with bytes - Purpose: Expected digest text
pub fn hex_sha256(bytes: &[u8]) -> String {
    // Format every byte - Purpose: Lowercase hexadecimal
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

// Define a function called git with a folder and arguments - Purpose: Run git with fixed identity and date so commits repeat
pub fn git(folder: &Path, arguments: &[&str]) -> String {
    // Start the command - Purpose: Work inside the folder
    let mut command = Command::new("git");
    // Fix identity, date and settings - Purpose: The same commit identifier on every machine
    command.current_dir(folder).args(arguments).env("GIT_AUTHOR_NAME", "tester").env("GIT_AUTHOR_EMAIL", "none").env("GIT_COMMITTER_NAME", "tester").env("GIT_COMMITTER_EMAIL", "none").env("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z").env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z").env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_CONFIG_NOSYSTEM", "1");
    // Run it - Purpose: Collect the answer
    let output = command.output().unwrap();
    // Require success - Purpose: A broken setup must not look like a finding
    assert!(output.status.success(), "git {arguments:?}: {}", String::from_utf8_lossy(&output.stderr));
    // Return the answer - Purpose: Often a commit identifier
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

// Define a function called make_repository with a folder and more git init arguments - Purpose: A repository with one commit of two files
pub fn make_repository(folder: &Path, extra: &[&str]) -> String {
    // Make the folder - Purpose: git needs it
    std::fs::create_dir_all(folder).unwrap();
    // Initialise - Purpose: Empty repository
    git(folder, &[&["init", "-q", "-b", "main"], extra].concat());
    // Write the files - Purpose: A nested file makes a second tree
    put(folder, "train.py", b"print(1)\n");
    // Write the nested file - Purpose: Exercise tree walking
    put(folder, "library/util.py", b"x = 2\n");
    // Stage them - Purpose: Prepare the commit
    git(folder, &["add", "."]);
    // Commit - Purpose: Fixed message
    git(folder, &["commit", "-q", "-m", "first"]);
    // Return the identifier - Purpose: The record names it
    git(folder, &["rev-parse", "HEAD"])
}

// Define a function called make_layout with a folder - Purpose: A tiny container image layout and its manifest digest
pub fn make_layout(folder: &Path) -> String {
    // Name the two blobs - Purpose: One configuration and one layer
    let (config, layer) = (b"{}".to_vec(), b"layer bytes".to_vec());
    // Build the manifest text - Purpose: It names both blobs by digest
    let manifest = format!("{{\"schemaVersion\":2,\"config\":{{\"digest\":\"sha256:{}\"}},\"layers\":[{{\"digest\":\"sha256:{}\"}}]}}", hex_sha256(&config), hex_sha256(&layer));
    // Write the marker file - Purpose: Marks the folder as an image layout
    put(folder, "oci-layout", b"{\"imageLayoutVersion\":\"1.0.0\"}");
    // Loop block: write every blob under its digest - Purpose: The layout rule
    for blob in [config, layer, manifest.clone().into_bytes()] { put(folder, &format!("blobs/sha256/{}", hex_sha256(&blob)), &blob); }
    // Return the manifest digest - Purpose: The record names it
    hex_sha256(manifest.as_bytes())
}

// Define the structure called World - Purpose: A complete good example: model, artifacts and record
pub struct World { pub folder: PathBuf, pub commit: String, pub image: String }

// Define a function called make_world with a name - Purpose: Build the good example every test can then damage
pub fn make_world(name: &str) -> World {
    // Make the folder - Purpose: Fresh place
    let folder = scratch(name);
    // Write the model, dataset, configuration and base model - Purpose: The plain artifacts
    for (file, bytes) in [("model.bin", "model"), ("data/a.csv", "a,1\n"), ("data/sub/b.csv", "b,2\n"), ("config.yaml", "rate: 1\n"), ("base.bin", "base")] { put(&folder, file, bytes.as_bytes()); }
    // Make the repository - Purpose: The code artifact
    let commit = make_repository(&folder.join("code"), &[]);
    // Make the image - Purpose: The container artifact
    let image = make_layout(&folder.join("image"));
    // Compute the listing by hand - Purpose: An independent statement of the directory digest rule
    let listing = format!("{}  a.csv\n{}  sub/b.csv\n", hex_sha256(b"a,1\n"), hex_sha256(b"b,2\n"));
    // Write the record - Purpose: Five links, one per role
    let record = serde_json::json!({"schema_version": 1, "subject": {"name": "model", "digest": format!("sha256:{}", hex_sha256(b"model"))}, "links": [
        // The dataset link - Purpose: One claim of the good example
        {"role": "dataset", "name": "data", "digest": format!("directory_sha256:{}", hex_sha256(listing.as_bytes())), "location": "data"},
        // The code link - Purpose: One claim of the good example
        {"role": "code", "name": "trainer", "digest": format!("git_commit:{commit}"), "location": "code"},
        // The configuration link - Purpose: One claim of the good example
        {"role": "configuration", "name": "settings", "digest": format!("sha256:{}", hex_sha256(b"rate: 1\n")), "location": "config.yaml"},
        // The container link - Purpose: One claim of the good example
        {"role": "container", "name": "image", "digest": format!("sha256:{image}"), "location": "image"},
        // The base_model link - Purpose: One claim of the good example
        {"role": "base_model", "name": "base", "digest": format!("sha256:{}", hex_sha256(b"base")), "location": "base.bin"}]});
    // Save it - Purpose: The program reads it
    put(&folder, "record.json", record.to_string().as_bytes());
    // Return the world - Purpose: Hand it to the test
    World { folder, commit, image }
}

// Define a function called run with a folder and arguments - Purpose: Run the real program and return its exit code and both streams
pub fn run(folder: &Path, arguments: &[&str]) -> (i32, String, String) {
    // Run it inside the folder - Purpose: Relative arguments keep output portable
    let output = Command::new(env!("CARGO_BIN_EXE_training_provenance_verifier")).current_dir(folder).args(arguments).output().unwrap();
    // Return the three parts - Purpose: Tests assert on each
    (output.status.code().unwrap_or(-1), String::from_utf8(output.stdout).unwrap(), String::from_utf8(output.stderr).unwrap())
}

// Define a function called verify with a folder - Purpose: The usual command, answered as JSON
pub fn verify(folder: &Path) -> (i32, serde_json::Value) {
    // Run the command - Purpose: Model and record in the folder
    let (code, output, _) = run(folder, &["verify", "--model", "model.bin", "--record", "record.json", "--format", "json"]);
    // Parse the report - Purpose: Null when there is none
    (code, serde_json::from_str(&output).unwrap_or(serde_json::Value::Null))
}

// Define a function called status with a report and a role - Purpose: Read the status of one link
pub fn status(report: &serde_json::Value, role: &str) -> String {
    // Find the link of that role - Purpose: One per role in the example
    report["links"].as_array().and_then(|links| links.iter().find(|link| link["role"] == role)).map(|link| link["status"].as_str().unwrap().to_string()).unwrap_or_default()
}
