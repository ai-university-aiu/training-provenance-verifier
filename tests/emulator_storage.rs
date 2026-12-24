// Build these tests only with the cloud feature - Purpose: The default build has no cloud code
#![cfg(feature = "cloud_storage")]
// Share the helpers - Purpose: Digests and folders
mod common;
// Import the message authentication code - Purpose: Sign Azurite requests with an established library
use hmac::{Hmac, KeyInit, Mac};
// Import base64 - Purpose: Azure signature form
use base64::Engine;
// Import the store pieces - Purpose: Seed the Amazon look-alike
use object_store::ObjectStoreExt;
// Import the process runner - Purpose: curl prepares the emulators and the program is run
use std::process::Command;

// Define the constant called AZURE_KEY - Purpose: The public development key of Azurite from Microsoft's documentation, not a secret
const AZURE_KEY: &str = "Eby8vdM02xNOcqFlqUwJPLlmEtlCDXJ1OUzFT50uSRZ6IFsuFq2UVErCz4I6tq/K1SZFPTOtr/KBHBeksoGMGw==";

// Define the constant called CLOUD_KEYS - Purpose: Every object a check uploads, for clean up
const CLOUD_KEYS: [&str; 6] = ["run/model.bin", "run/data/a.csv", "run/data/sub/b.csv", "run/config.yaml", "run/record.json", "run/policy.json"];

// Define a function called curl with arguments and a body - Purpose: One request to a local emulator, answering the status code
fn curl(arguments: &[&str], body: &[u8]) -> u16 {
    // Import writing - Purpose: Send the body through standard input
    use std::io::Write;
    // Start curl - Purpose: Only loopback addresses are passed in
    let mut child = Command::new("curl").args(["-s", "-m", "30", "-o", "/dev/null", "-w", "%{http_code}", "--data-binary", "@-"]).args(arguments).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
    // Send the body - Purpose: Then close the input
    child.stdin.take().unwrap().write_all(body).unwrap();
    // Read the status - Purpose: Zero means no answer
    String::from_utf8_lossy(&child.wait_with_output().unwrap().stdout).trim().parse().unwrap_or(0)
}

// Define a function called azure with a method, container, blob and body - Purpose: A signed Azurite request
fn azure(method: &str, container: &str, blob: &str, body: &[u8]) -> u16 {
    // Read the date - Purpose: Part of the signed text
    let date = String::from_utf8(Command::new("date").args(["-u", "+%a, %d %b %Y %H:%M:%S GMT"]).output().unwrap().stdout).unwrap().trim().to_string();
    // Name the length and blob headers - Purpose: Only a blob upload has them
    let (length, kind) = (if body.is_empty() { String::new() } else { body.len().to_string() }, if blob.is_empty() { "" } else { "x-ms-blob-type:BlockBlob\n" });
    // Name the resource - Purpose: Path and query of the signed text
    let (path, query) = if blob.is_empty() { (container.to_string(), "\nrestype:container") } else { (format!("{container}/{blob}"), "") };
    // Build the text to sign - Purpose: The Shared Key layout
    let text = format!("{method}\n\n\n{length}\n\n\n\n\n\n\n\n\n{kind}x-ms-date:{date}\nx-ms-version:2021-08-06\n/devstoreaccount1/devstoreaccount1/{path}{query}");
    // Decode the key - Purpose: It is stored in base64
    let key = base64::engine::general_purpose::STANDARD.decode(AZURE_KEY).unwrap();
    // Sign - Purpose: HMAC over SHA-256
    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(&key).unwrap();
    // Feed the text - Purpose: The signature input
    mac.update(text.as_bytes());
    // Build the headers - Purpose: Date, version and signature
    let (date_header, authorization) = (format!("x-ms-date: {date}"), format!("Authorization: SharedKey devstoreaccount1:{}", base64::engine::general_purpose::STANDARD.encode(mac.finalize().into_bytes())));
    // Build the address - Purpose: A container request has a query
    let url = format!("http://127.0.0.1:10000/devstoreaccount1/{path}{}", if blob.is_empty() { "?restype=container" } else { "" });
    // Collect the arguments - Purpose: Method and headers
    let mut arguments = vec!["-X", method, "-H", &date_header, "-H", "x-ms-version: 2021-08-06", "-H", "Content-Type:", "-H", &authorization];
    // Conditional block: blob type header - Purpose: Required for upload
    if !blob.is_empty() { arguments.extend(["-H", "x-ms-blob-type: BlockBlob"]); }
    // Add the address - Purpose: Last argument
    arguments.push(&url);
    // Send - Purpose: Answer the status
    curl(&arguments, body)
}

// Define a function called check with a platform name, base address, environment and uploader - Purpose: The same whole-command checks on every platform
fn check(name: &str, base: &str, environment: &[(&str, &str)], upload: &dyn Fn(&str, &[u8])) {
    // Name the artifacts - Purpose: A file, a folder and the model
    let files: [(&str, &[u8]); 4] = [("run/model.bin", b"model"), ("run/data/a.csv", b"a,1\n"), ("run/data/sub/b.csv", b"b,2\n"), ("run/config.yaml", b"rate: 1\n")];
    // Loop block: upload each - Purpose: Seed the emulator
    for (key, bytes) in files { upload(key, bytes); }
    // State the folder rule - Purpose: Independent listing
    let listing = format!("{}  a.csv\n{}  sub/b.csv\n", common::hex_sha256(b"a,1\n"), common::hex_sha256(b"b,2\n"));
    // Build the record - Purpose: Relative locations under a cloud record folder
    let record = serde_json::json!({"schema_version":1,"subject":{"name":"m","digest":format!("sha256:{}", common::hex_sha256(b"model"))},"links":[{"role":"dataset","name":"d","digest":format!("directory_sha256:{}", common::hex_sha256(listing.as_bytes())),"location":"data"},{"role":"configuration","name":"c","digest":format!("sha256:{}", common::hex_sha256(b"rate: 1\n")),"location":"config.yaml"}]});
    // Upload it and a policy - Purpose: Documents are read from the store too
    upload("run/record.json", record.to_string().as_bytes());
    // Upload the policy - Purpose: Two roles
    upload("run/policy.json", b"{\"schema_version\":1,\"required_roles\":[\"dataset\",\"configuration\"]}");
    // Define the run - Purpose: The real program with the standard emulator variables
    let run = || { let output = Command::new(env!("CARGO_BIN_EXE_training_provenance_verifier")).envs(environment.iter().copied()).args(["verify", "--model", &format!("{base}/run/model.bin"), "--record", &format!("{base}/run/record.json"), "--policy", &format!("{base}/run/policy.json")]).output().unwrap(); (output.status.code(), format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr))) };
    // Require success - Purpose: Every link verifies
    let (code, text) = run();
    // Check it - Purpose: Name the platform on failure
    assert_eq!(code, Some(0), "{name}: {text}");
    // Change one dataset object - Purpose: The damage
    upload("run/data/a.csv", b"a,2\n");
    // Require a finding - Purpose: Seen through the adapter
    let (code, text) = run();
    // Check it - Purpose: The dataset is the mismatch
    assert!(code == Some(1) && text.contains("dataset d: mismatch"), "{name}: {text}");
}

// Define a function called enabled - Purpose: Emulator tests run only when asked
fn enabled(name: &str) -> bool {
    // Read the switch - Purpose: Only the value 1
    let on = std::env::var("EMULATOR_TESTS").is_ok_and(|value| value == "1");
    // Conditional block: say so when skipped - Purpose: A silent pass would mislead
    if !on { println!("SKIPPED {name}: set EMULATOR_TESTS=1 to run against the local emulator"); }
    // Return the switch - Purpose: The test returns early
    on
}

// Define a function called unique - Purpose: A bucket name no other tool or run uses
fn unique() -> String { format!("training-provenance-verifier-{}", std::process::id()) }

// Test: Amazon form against moto - Purpose: Dummy credentials on a local emulator
#[test]
// Define the test called amazon_emulator - Purpose: Dummy credentials on a local emulator
fn amazon_emulator() {
    // Conditional block: skip unless asked - Purpose: Plain tests use no network
    if !enabled("amazon") { return; }
    // Name and create the bucket - Purpose: Unique to this run
    let bucket = unique();
    // Create it - Purpose: moto accepts an unsigned request
    assert_eq!(curl(&["-X", "PUT", &format!("http://127.0.0.1:5001/{bucket}")], b""), 200);
    // Open a store with dummy keys - Purpose: moto refuses unsigned object uploads
    let store = object_store::aws::AmazonS3Builder::new().with_endpoint("http://127.0.0.1:5001").with_allow_http(true).with_region("us-east-1").with_access_key_id("test").with_secret_access_key("test").with_bucket_name(&bucket).build().unwrap();
    // Make a runtime - Purpose: Uploading is asynchronous
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    // Run the checks - Purpose: Upload through the storage library
    check("amazon", &format!("s3://{bucket}"), &[("AWS_ENDPOINT", "http://127.0.0.1:5001"), ("AWS_ALLOW_HTTP", "true"), ("AWS_REGION", "us-east-1"), ("AWS_ACCESS_KEY_ID", "test"), ("AWS_SECRET_ACCESS_KEY", "test")], &|key, bytes| { runtime.block_on(store.put(&object_store::path::Path::from(key), bytes.to_vec().into())).unwrap(); });
    // Loop block: remove every object - Purpose: Leave the shared emulator clean
    for key in CLOUD_KEYS { runtime.block_on(store.delete(&object_store::path::Path::from(key))).unwrap(); }
    // Remove the bucket - Purpose: Only what this test made
    assert_eq!(curl(&["-X", "DELETE", &format!("http://127.0.0.1:5001/{bucket}")], b""), 204);
}

// Test: Google form against fake-gcs-server - Purpose: Objects are seeded through its own interface
#[test]
// Define the test called google_emulator - Purpose: Objects are seeded through its own interface
fn google_emulator() {
    // Conditional block: skip unless asked - Purpose: Plain tests use no network
    if !enabled("google") { return; }
    // Name and create the bucket - Purpose: Unique to this run
    let bucket = unique();
    // Create it - Purpose: JSON interface
    assert_eq!(curl(&["-X", "POST", "-H", "Content-Type: application/json", "http://127.0.0.1:4443/storage/v1/b"], format!("{{\"name\":\"{bucket}\"}}").as_bytes()), 200);
    // Run the checks - Purpose: Read and list through the adapter
    check("google", &format!("gs://{bucket}"), &[("STORAGE_EMULATOR_HOST", "127.0.0.1:4443")], &|key, bytes| assert_eq!(curl(&["-X", "POST", "-H", "Content-Type: application/octet-stream", &format!("http://127.0.0.1:4443/upload/storage/v1/b/{bucket}/o?uploadType=media&name={}", key.replace('/', "%2F"))], bytes), 200));
    // Loop block: remove every object - Purpose: Leave the shared emulator clean
    for key in CLOUD_KEYS { curl(&["-X", "DELETE", &format!("http://127.0.0.1:4443/storage/v1/b/{bucket}/o/{}", key.replace('/', "%2F"))], b""); }
    // Remove the bucket - Purpose: Only what this test made
    curl(&["-X", "DELETE", &format!("http://127.0.0.1:4443/storage/v1/b/{bucket}")], b"");
}

// Test: Azure form against Azurite - Purpose: Through its blob endpoint
#[test]
// Define the test called azure_emulator - Purpose: Through its blob endpoint
fn azure_emulator() {
    // Conditional block: skip unless asked - Purpose: Plain tests use no network
    if !enabled("azure") { return; }
    // Name and create the container - Purpose: Unique to this run
    let container = unique();
    // Create it - Purpose: Signed request
    assert_eq!(azure("PUT", &container, "", b""), 201);
    // Run the checks - Purpose: Read and list through the adapter
    check("azure", &format!("abfss://{container}"), &[("AZURE_STORAGE_USE_EMULATOR", "true")], &|key, bytes| assert_eq!(azure("PUT", &container, key, bytes), 201));
    // Remove the container - Purpose: Leave the shared emulator clean
    assert_eq!(azure("DELETE", &container, "", b""), 202);
}
