// Share the helpers - Purpose: Folders and digests
mod common;
// Import the property tool - Purpose: Many random cases
use proptest::prelude::*;
// Import the digests under test - Purpose: File and folder rules
use training_provenance_verifier::directory_digest::{directory_digest_compute, file_digest_compute};
// Import the strict reader - Purpose: Hostile bytes must not crash it
use training_provenance_verifier::record::record_parse;

// Generate the tests - Purpose: Forty cases each keeps the run short
proptest! {
    // Set the case count - Purpose: Speed
    #![proptest_config(ProptestConfig::with_cases(40))]

    // Test: any single byte change changes both digests - Purpose: The central promise
    #[test]
    // Define the test called any_byte_change_changes_the_digests - Purpose: The central promise
    fn any_byte_change_changes_the_digests(mut bytes in prop::collection::vec(any::<u8>(), 1..300), position in any::<prop::sample::Index>()) {
        // Make a folder - Purpose: One file
        let folder = common::scratch("property_change");
        // Write it - Purpose: First state
        common::put(&folder, "f", &bytes);
        // Digest both ways - Purpose: Before
        let before = (file_digest_compute(&folder.join("f")).unwrap(), directory_digest_compute(&folder, &folder).unwrap());
        // Require the file rule - Purpose: Matches an independent computation
        prop_assert_eq!(&before.0, &common::hex_sha256(&bytes));
        // Flip one byte - Purpose: The change
        let at = position.index(bytes.len());
        // Apply it - Purpose: Exactly one bit
        bytes[at] ^= 1;
        // Write again - Purpose: Second state
        common::put(&folder, "f", &bytes);
        // Require both digests to differ - Purpose: The change is seen
        prop_assert_ne!(before.0, file_digest_compute(&folder.join("f")).unwrap());
        // Check the folder digest too - Purpose: Same promise
        prop_assert_ne!(before.1, directory_digest_compute(&folder, &folder).unwrap());
    }

    // Test: random bytes never crash the reader - Purpose: Untrusted input
    #[test]
    // Define the test called random_records_never_panic - Purpose: Untrusted input
    fn random_records_never_panic(bytes in prop::collection::vec(any::<u8>(), 0..400)) {
        // Parse and ignore the answer - Purpose: Only a panic fails
        let _ = record_parse(&bytes);
    }
}
