// Build these tests only with the cloud feature - Purpose: The default build has no cloud code
#![cfg(feature = "cloud_storage")]
// Share the helpers - Purpose: Digests
mod common;
// Import the adapter - Purpose: The code under test
use training_provenance_verifier::cloud_storage::CloudStorage;
// Import the reader seam - Purpose: Call it as the core does
use training_provenance_verifier::artifact_source::ObjectReader;
// Import the store pieces - Purpose: A simulated cloud in memory
use object_store::{memory::InMemory, path::Path, ObjectStore, ObjectStoreExt};
// Import shared pointers - Purpose: Share the store
use std::sync::Arc;

// Define a function called adapter - Purpose: An adapter whose every container is one seeded memory store
fn adapter() -> CloudStorage {
    // Make the store - Purpose: Empty
    let store = Arc::new(InMemory::new());
    // Make a runtime - Purpose: Seeding is asynchronous
    let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
    // Loop block: seed three objects - Purpose: A file, a folder and a neighbour with a similar name
    for (key, text) in [("data/a.csv", "a,1\n"), ("data/sub/b.csv", "b,2\n"), ("database", "other")] { runtime.block_on(store.put(&Path::from(key), text.into())).unwrap(); }
    // Build the adapter - Purpose: The factory ignores the container
    CloudStorage::cloud_storage_new(Box::new(move |_| Ok(store.clone() as Arc<dyn ObjectStore>))).unwrap()
}

// Test: digests over all three address forms - Purpose: The same rule as local files
#[test]
// Define the test called cloud_digests_equal_local_digests - Purpose: The same rule as local files
fn cloud_digests_equal_local_digests() {
    // Build the adapter - Purpose: Simulated cloud
    let cloud = adapter();
    // State the folder rule - Purpose: Independent listing
    let listing = format!("{}  a.csv\n{}  sub/b.csv\n", common::hex_sha256(b"a,1\n"), common::hex_sha256(b"b,2\n"));
    // Loop block: each platform form - Purpose: No platform is second class
    for base in ["gs://bucket", "s3://bucket", "abfss://container@account.dfs.core.windows.net"] {
        // Require the file digest - Purpose: Streamed object
        assert_eq!(cloud.object_reader_file_digest(&format!("{base}/data/a.csv")).unwrap(), common::hex_sha256(b"a,1\n"));
        // Require the folder digest - Purpose: The neighbour is not included
        assert_eq!(cloud.object_reader_directory_digest(&format!("{base}/data")).unwrap(), common::hex_sha256(listing.as_bytes()));
        // Require an absent object to fail - Purpose: Missing evidence
        assert!(cloud.object_reader_file_digest(&format!("{base}/absent")).is_err());
        // Require an empty folder to fail - Purpose: Nothing is not a pass
        assert!(cloud.object_reader_directory_digest(&format!("{base}/nothing")).is_err());
    }
    // Require the size limit on documents - Purpose: Records are bounded
    assert!(cloud.object_reader_read("gs://bucket/database", 2).is_err());
}
