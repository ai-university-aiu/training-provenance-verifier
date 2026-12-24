// Share the helpers - Purpose: One description of the good example
mod common;
// Import the helpers - Purpose: Real files, real git, real program
use common::*;

// Test: the good example passes - Purpose: Every role verifies against real artifacts
#[test]
// Define the test called every_link_of_a_good_record_verifies - Purpose: Every role verifies against real artifacts
fn every_link_of_a_good_record_verifies() {
    // Build and run - Purpose: Nothing is damaged
    let (code, report) = verify(&make_world("good").folder);
    // Require success - Purpose: Exit code zero and the passing verdict
    assert_eq!((code, report["verdict"].as_str()), (0, Some("all_links_verified")), "{report}");
    // Loop block: check each role - Purpose: No role may pass by being skipped
    for role in ["dataset", "code", "configuration", "container", "base_model"] { assert_eq!(status(&report, role), "verified", "{role}: {report}"); }
}

// Test: one changed byte - Purpose: A swapped dataset file is caught on that link alone
#[test]
// Define the test called changed_dataset_byte_is_a_mismatch_on_that_link_only - Purpose: A swapped dataset file is caught on that link alone
fn changed_dataset_byte_is_a_mismatch_on_that_link_only() {
    // Build the world - Purpose: Start good
    let world = make_world("dataset_changed");
    // Change one file - Purpose: The damage
    put(&world.folder, "data/sub/b.csv", b"b,3\n");
    // Run - Purpose: Re-check
    let (code, report) = verify(&world.folder);
    // Require the finding - Purpose: Only the dataset fails
    assert_eq!((code, status(&report, "dataset"), status(&report, "configuration")), (1, "mismatch".into(), "verified".into()));
}

// Test: an added file changes the folder digest - Purpose: Extra data is not silently accepted
#[test]
// Define the test called added_dataset_file_is_a_mismatch - Purpose: Extra data is not silently accepted
fn added_dataset_file_is_a_mismatch() {
    // Build the world - Purpose: Start good
    let world = make_world("dataset_added");
    // Add a file - Purpose: The damage
    put(&world.folder, "data/c.csv", b"c\n");
    // Require the finding - Purpose: Exit code one
    assert_eq!(verify(&world.folder).0, 1);
}

// Test: swapped model - Purpose: The subject itself is checked
#[test]
// Define the test called changed_model_is_a_mismatch - Purpose: The subject itself is checked
fn changed_model_is_a_mismatch() {
    // Build the world - Purpose: Start good
    let world = make_world("model_changed");
    // Change the model - Purpose: The damage
    put(&world.folder, "model.bin", b"other");
    // Run - Purpose: Re-check
    let (code, report) = verify(&world.folder);
    // Require the finding - Purpose: The subject is the mismatch
    assert_eq!((code, report["subject"]["status"].as_str()), (1, Some("mismatch")));
}

// Test: missing artifact - Purpose: Lost evidence is never a pass
#[test]
// Define the test called removed_configuration_is_missing_evidence_with_exit_three - Purpose: Lost evidence is never a pass
fn removed_configuration_is_missing_evidence_with_exit_three() {
    // Build the world - Purpose: Start good
    let world = make_world("config_removed");
    // Remove the file - Purpose: The damage
    std::fs::remove_file(world.folder.join("config.yaml")).unwrap();
    // Run - Purpose: Re-check
    let (code, report) = verify(&world.folder);
    // Require missing evidence - Purpose: Exit code three
    assert_eq!((code, status(&report, "configuration"), report["verdict"].as_str()), (3, "missing_evidence".into(), Some("incomplete_evidence")));
}

// Test: a commit that does not exist - Purpose: A wrong commit note is noticed
#[test]
// Define the test called unknown_commit_is_missing_evidence - Purpose: A wrong commit note is noticed
fn unknown_commit_is_missing_evidence() {
    // Build the world - Purpose: Start good
    let world = make_world("commit_unknown");
    // Name another commit - Purpose: The edited note
    let record = std::fs::read_to_string(world.folder.join("record.json")).unwrap().replace(&world.commit, &"1".repeat(40));
    // Save it - Purpose: The damage
    put(&world.folder, "record.json", record.as_bytes());
    // Run - Purpose: Re-check
    let (code, report) = verify(&world.folder);
    // Require missing evidence - Purpose: The commit is not there
    assert_eq!((code, status(&report, "code")), (3, "missing_evidence".into()));
}

// Test: a corrupted git object - Purpose: git's own answer is re-hashed
#[test]
// Define the test called replaced_git_file_object_is_not_verified - Purpose: git's own answer is re-hashed
fn replaced_git_file_object_is_not_verified() {
    // Build the world - Purpose: Start good
    let world = make_world("git_corrupt");
    // Find two file objects - Purpose: One will take the place of the other
    let (first, second) = (git(&world.folder.join("code"), &["rev-parse", "HEAD:train.py"]), git(&world.folder.join("code"), &["rev-parse", "HEAD:library/util.py"]));
    // Name their loose files - Purpose: git stores each object under its identifier
    let file = |id: &str| world.folder.join("code/.git/objects").join(&id[..2]).join(&id[2..]);
    // Allow writing - Purpose: git marks objects read only
    std::fs::remove_file(file(&first)).unwrap();
    // Put the wrong content under the name - Purpose: The damage
    std::fs::copy(file(&second), file(&first)).unwrap();
    // Run - Purpose: Re-check
    let (code, report) = verify(&world.folder);
    // Require a mismatch - Purpose: The name no longer fits the content
    assert_eq!((code, status(&report, "code")), (1, "mismatch".into()), "{report}");
}

// Test: repositories using the longer identifiers - Purpose: Both git hash forms work
#[test]
// Define the test called a_sha256_git_repository_verifies - Purpose: Both git hash forms work
fn a_sha256_git_repository_verifies() {
    // Make the folder - Purpose: Fresh place
    let folder = scratch("git_sha256");
    // Make the repository - Purpose: Long identifiers
    let commit = make_repository(&folder.join("code"), &["--object-format=sha256"]);
    // Write the model - Purpose: The subject
    put(&folder, "model.bin", b"m");
    // Write the record - Purpose: One code link
    put(&folder, "record.json", serde_json::json!({"schema_version":1,"subject":{"name":"m","digest":format!("sha256:{}", hex_sha256(b"m"))},"links":[{"role":"code","name":"c","digest":format!("git_commit:{commit}"),"location":"code"}]}).to_string().as_bytes());
    // Run - Purpose: Re-check
    let (_, report) = verify(&folder);
    // Require the link to verify - Purpose: The other roles are missing but code holds
    assert_eq!((commit.len(), status(&report, "code")), (64, "verified".into()), "{report}");
}

// Test: borrowed objects - Purpose: A repository may not reach outside the root
#[test]
// Define the test called a_git_folder_with_alternates_is_refused - Purpose: A repository may not reach outside the root
fn a_git_folder_with_alternates_is_refused() {
    // Build the world - Purpose: Start good
    let world = make_world("git_alternates");
    // Add the pointer - Purpose: The attack
    put(&world.folder, "code/.git/objects/info/alternates", b"/somewhere/objects\n");
    // Run - Purpose: Re-check
    assert_eq!(status(&verify(&world.folder).1, "code"), "missing_evidence");
}

// Test: a damaged layer - Purpose: Every blob of the image is re-hashed
#[test]
// Define the test called changed_image_layer_is_a_mismatch - Purpose: Every blob of the image is re-hashed
fn changed_image_layer_is_a_mismatch() {
    // Build the world - Purpose: Start good
    let world = make_world("layer_changed");
    // Damage the layer blob - Purpose: The name stays, the content changes
    put(&world.folder, &format!("image/blobs/sha256/{}", hex_sha256(b"layer bytes")), b"evil");
    // Run - Purpose: Re-check
    let (code, report) = verify(&world.folder);
    // Require the finding - Purpose: Mismatch on the container
    assert_eq!((code, status(&report, "container")), (1, "mismatch".into()));
}

// Test: a manifest file on its own - Purpose: The simple form of the container link
#[test]
// Define the test called a_manifest_file_verifies_by_its_own_digest - Purpose: The simple form of the container link
fn a_manifest_file_verifies_by_its_own_digest() {
    // Build the world - Purpose: Start good
    let world = make_world("manifest_file");
    // Point the record at the manifest blob - Purpose: A file instead of a layout folder
    let record = std::fs::read_to_string(world.folder.join("record.json")).unwrap().replace("\"location\":\"image\"", &format!("\"location\":\"image/blobs/sha256/{}\"", world.image));
    // Save it - Purpose: The new record
    put(&world.folder, "record.json", record.as_bytes());
    // Require success - Purpose: The digest of the file is the image digest
    assert_eq!(status(&verify(&world.folder).1, "container"), "verified");
}

// Test: escaping the root - Purpose: Locations may not leave the declared folder
#[test]
// Define the test called locations_leaving_the_root_are_refused - Purpose: Locations may not leave the declared folder
fn locations_leaving_the_root_are_refused() {
    // Make an outside file - Purpose: The target of the attack
    let outside = scratch("outside_target");
    // Write it - Purpose: Same content as the real configuration so only confinement can refuse it
    put(&outside, "config.yaml", b"rate: 1\n");
    // Loop block: try each way out - Purpose: Parent steps, absolute paths and symbolic links
    for (index, location) in ["../secret".to_string(), outside.join("config.yaml").display().to_string(), "link".to_string()].iter().enumerate() {
        // Build the world - Purpose: Start good
        let world = make_world(&format!("escape_{index}"));
        // Add the link - Purpose: Used by the third case
        std::os::unix::fs::symlink(outside.join("config.yaml"), world.folder.join("link")).unwrap();
        // Edit the record - Purpose: Point at the outside
        let record = std::fs::read_to_string(world.folder.join("record.json")).unwrap().replace("\"config.yaml\"", &serde_json::json!(location).to_string());
        // Save it - Purpose: The attack
        put(&world.folder, "record.json", record.as_bytes());
        // Require refusal - Purpose: Never verified
        assert_eq!(status(&verify(&world.folder).1, "configuration"), "missing_evidence", "{location}");
    }
}

// Test: symbolic link inside a hashed folder - Purpose: A folder digest may not pull in outside files
#[test]
// Define the test called a_dataset_link_that_leaves_the_root_is_refused - Purpose: A folder digest may not pull in outside files
fn a_dataset_link_that_leaves_the_root_is_refused() {
    // Build the world - Purpose: Start good
    let world = make_world("dataset_link");
    // Add the link - Purpose: The attack
    std::os::unix::fs::symlink("/etc/hostname", world.folder.join("data/outside")).unwrap();
    // Require refusal - Purpose: Never verified
    assert_eq!(status(&verify(&world.folder).1, "dataset"), "missing_evidence");
}

// Test: required roles - Purpose: A dropped link is a finding
#[test]
// Define the test called a_missing_required_role_is_a_finding_and_a_policy_can_change_it - Purpose: A dropped link is a finding
fn a_missing_required_role_is_a_finding_and_a_policy_can_change_it() {
    // Build the world - Purpose: Start good
    let world = make_world("roles");
    // Keep only the configuration link - Purpose: Others are dropped
    let mut record: serde_json::Value = serde_json::from_slice(&std::fs::read(world.folder.join("record.json")).unwrap()).unwrap();
    // Cut the list - Purpose: The damage
    record["links"] = serde_json::json!([record["links"][2].clone()]);
    // Save it - Purpose: The new record
    put(&world.folder, "record.json", record.to_string().as_bytes());
    // Run - Purpose: Default policy
    let (code, report) = verify(&world.folder);
    // Require both missing roles - Purpose: The default asks for three
    assert_eq!((code, report["missing_required_roles"].clone()), (1, serde_json::json!(["dataset", "code"])));
    // Write a smaller policy - Purpose: The team decides
    put(&world.folder, "policy.json", b"{\"schema_version\":1,\"required_roles\":[\"configuration\"]}");
    // Require success under it - Purpose: The policy is obeyed
    assert_eq!(run(&world.folder, &["verify", "--model", "model.bin", "--record", "record.json", "--policy", "policy.json"]).0, 0);
}

// Test: the hash chain - Purpose: A careless edit breaks it and a saved head catches a careful one
#[test]
// Define the test called hash_chain_is_checked_when_present - Purpose: A careless edit breaks it and a saved head catches a careful one
fn hash_chain_is_checked_when_present() {
    // Build the world - Purpose: Start good
    let world = make_world("chain");
    // Read the record - Purpose: Add chain values
    let mut record: serde_json::Value = serde_json::from_slice(&std::fs::read(world.folder.join("record.json")).unwrap()).unwrap();
    // Start from the subject - Purpose: The stated rule
    let mut previous = hex_sha256(record["subject"]["digest"].as_str().unwrap().as_bytes());
    // Loop block: chain every link - Purpose: An independent statement of the rule
    for link in record["links"].as_array_mut().unwrap() {
        // Compute the value - Purpose: Previous, role, name, digest, location
        previous = hex_sha256(["role", "name", "digest", "location"].iter().fold(format!("{previous}\n"), |text, key| text + link[*key].as_str().unwrap() + "\n").as_bytes());
        // Store it - Purpose: Part of the record
        link["chain_sha256"] = serde_json::json!(previous);
    }
    // Save it - Purpose: The chained record
    put(&world.folder, "record.json", record.to_string().as_bytes());
    // Require intact - Purpose: With the right head
    assert_eq!(run(&world.folder, &["verify", "--model", "model.bin", "--record", "record.json", "--expected_chain_head", &previous]).0, 0);
    // Require a finding for a wrong head - Purpose: The saved head catches a rewrite
    assert_eq!(run(&world.folder, &["verify", "--model", "model.bin", "--record", "record.json", "--expected_chain_head", &"0".repeat(64)]).0, 1);
    // Edit one name - Purpose: The careless edit
    record["links"][0]["name"] = serde_json::json!("renamed");
    // Save it - Purpose: The damage
    put(&world.folder, "record.json", record.to_string().as_bytes());
    // Run - Purpose: Re-check
    let (code, report) = verify(&world.folder);
    // Require broken - Purpose: A finding
    assert_eq!((code, report["hash_chain"].as_str()), (1, Some("broken")));
}

// Test: bad documents - Purpose: Exit code two with a clear message
#[test]
// Define the test called bad_records_exit_two_and_unreadable_inputs_exit_three - Purpose: Exit code two with a clear message
fn bad_records_exit_two_and_unreadable_inputs_exit_three() {
    // Build the world - Purpose: Start good
    let world = make_world("bad_documents");
    // Name a good subject - Purpose: Shared by the cases
    let subject = format!("\"subject\":{{\"name\":\"m\",\"digest\":\"sha256:{}\"}}", hex_sha256(b"model"));
    // Loop block: each bad text - Purpose: Not JSON, repeated key, unknown field, unknown role, wrong digest form, control character, signed envelope
    for text in ["{".to_string(), format!("{{\"schema_version\":1,\"schema_version\":1,{subject},\"links\":[]}}"), format!("{{\"schema_version\":1,{subject},\"links\":[],\"extra\":1}}"), format!("{{\"schema_version\":1,{subject},\"links\":[{{\"role\":\"weights\",\"name\":\"x\"}}]}}"), format!("{{\"schema_version\":1,{subject},\"links\":[{{\"role\":\"configuration\",\"name\":\"x\",\"digest\":\"git_commit:{}\"}}]}}", "a".repeat(40)), format!("{{\"schema_version\":1,{subject},\"links\":[{{\"role\":\"code\",\"name\":\"a\\nb\"}}]}}"), "{\"payloadType\":\"x\",\"payload\":\"e30=\",\"signatures\":[]}".to_string()] {
        // Save it - Purpose: The bad record
        put(&world.folder, "bad.json", text.as_bytes());
        // Require exit two - Purpose: Schema error
        assert_eq!(run(&world.folder, &["check_schema", "--record", "bad.json"]).0, 2, "{text}");
    }
    // Require exit three for a missing record - Purpose: Unreadable input
    assert_eq!(run(&world.folder, &["verify", "--model", "model.bin", "--record", "absent.json"]).0, 3);
    // Require exit three for a missing model - Purpose: Unreadable input
    assert_eq!(run(&world.folder, &["verify", "--model", "absent.bin", "--record", "record.json"]).0, 3);
    // Make a huge record - Purpose: Over the size limit
    put(&world.folder, "huge.json", &vec![b' '; 4 * 1024 * 1024 + 1]);
    // Require refusal - Purpose: Size limits hold
    assert_eq!(run(&world.folder, &["check_schema", "--record", "huge.json"]).0, 2);
}

// Test: in-toto forms - Purpose: Both predicate types are read
#[test]
// Define the test called in_toto_statements_are_read - Purpose: Both predicate types are read
fn in_toto_statements_are_read() {
    // Build the world - Purpose: Start good
    let world = make_world("in_toto");
    // Build a build provenance statement - Purpose: One labelled dependency and one commit without a label
    let statement = serde_json::json!({"_type":"https://in-toto.io/Statement/v1","subject":[{"name":"model","digest":{"sha256":hex_sha256(b"model")}}],"predicateType":"https://slsa.dev/provenance/v1","predicate":{"buildDefinition":{"resolvedDependencies":[{"name":"cfg","uri":"config.yaml","digest":{"sha256":hex_sha256(b"rate: 1\n")},"annotations":{"role":"configuration"}},{"uri":"code","digest":{"gitCommit":world.commit}}]}}});
    // Save it - Purpose: The statement
    put(&world.folder, "statement.json", statement.to_string().as_bytes());
    // Run - Purpose: No dataset link, so one finding
    let (code, output, _) = run(&world.folder, &["verify", "--model", "model.bin", "--record", "statement.json", "--format", "json"]);
    // Parse it - Purpose: Inspect links
    let report: serde_json::Value = serde_json::from_str(&output).unwrap();
    // Require both links verified - Purpose: Only the dataset is missing
    assert_eq!((code, status(&report, "code"), status(&report, "configuration")), (1, "verified".into(), "verified".into()));
    // Build a statement with our own predicate - Purpose: The plain links inside
    let record: serde_json::Value = serde_json::from_slice(&std::fs::read(world.folder.join("record.json")).unwrap()).unwrap();
    // Wrap them - Purpose: Same links, in-toto envelope form
    let own = serde_json::json!({"_type":"https://in-toto.io/Statement/v1","subject":[{"name":"model","digest":{"sha256":hex_sha256(b"model")}}],"predicateType":"https://github.com/ai-university-aiu/training-provenance-verifier/predicate/v1","predicate":{"links":record["links"]}});
    // Save it - Purpose: The statement
    put(&world.folder, "own.json", own.to_string().as_bytes());
    // Require success - Purpose: All five links hold
    assert_eq!(run(&world.folder, &["verify", "--model", "model.bin", "--record", "own.json"]).0, 0);
}

// Test: the other commands - Purpose: explain reads no artifact and fingerprint helps write records
#[test]
// Define the test called explain_fingerprint_and_determinism - Purpose: explain reads no artifact and fingerprint helps write records
fn explain_fingerprint_and_determinism() {
    // Build the world - Purpose: Start good
    let world = make_world("commands");
    // Fingerprint the folder - Purpose: The helper command
    let listing = format!("{}  a.csv\n{}  sub/b.csv\n", hex_sha256(b"a,1\n"), hex_sha256(b"b,2\n"));
    // Require the digest - Purpose: The stated rule
    assert_eq!(run(&world.folder, &["fingerprint", "--location", "data"]).1.trim(), format!("directory_sha256:{}", hex_sha256(listing.as_bytes())));
    // Require identical text twice - Purpose: Determinism
    assert_eq!(run(&world.folder, &["verify", "--model", "model.bin", "--record", "record.json"]).1, run(&world.folder, &["verify", "--model", "model.bin", "--record", "record.json"]).1);
    // Remove the dataset - Purpose: explain must not care
    std::fs::remove_dir_all(world.folder.join("data")).unwrap();
    // Require explain to succeed and name the link - Purpose: Documents only
    let (code, output, _) = run(&world.folder, &["explain", "--record", "record.json"]);
    // Check the answer - Purpose: The dataset is listed
    assert!(code == 0 && output.contains("dataset") && output.contains("data"), "{output}");
}

// Test: a hostile repository setting - Purpose: A repository's own settings may not start a program
#[test]
// Define the test called a_partial_clone_setting_cannot_start_a_program - Purpose: A repository's own settings may not start a program
fn a_partial_clone_setting_cannot_start_a_program() {
    // Build the world - Purpose: Start good
    let world = make_world("git_hostile");
    // Name a marker file - Purpose: Its appearance would prove a program ran
    let marker = world.folder.join("ran");
    // Add a promisor remote with a shell command - Purpose: The attack through lazy fetching
    let settings = format!("[core]\n\trepositoryformatversion = 1\n\tsshCommand = touch {0}\n\tfsmonitor = touch {0}\n[extensions]\n\tpartialClone = origin\n[remote \"origin\"]\n\turl = ext::sh -c touch% {0}\n\tpromisor = true\n[protocol \"ext\"]\n\tallow = always\n", marker.display());
    // Save the settings - Purpose: Replace the repository configuration
    put(&world.folder, "code/.git/config", settings.as_bytes());
    // Find a file object - Purpose: Removing it makes git want to fetch
    let id = git(&world.folder, &["hash-object", "code/train.py"]);
    // Remove it - Purpose: The bait
    std::fs::remove_file(world.folder.join("code/.git/objects").join(&id[..2]).join(&id[2..])).unwrap();
    // Run - Purpose: Re-check
    let (_, report) = verify(&world.folder);
    // Require no program and no pass - Purpose: Both promises
    assert_eq!((marker.exists(), status(&report, "code")), (false, "missing_evidence".into()), "{report}");
}

// Test: a replacement reference - Purpose: git may not swap one commit for another
#[test]
// Define the test called replace_references_are_ignored - Purpose: git may not swap one commit for another
fn replace_references_are_ignored() {
    // Build the world - Purpose: Start good
    let world = make_world("git_replace");
    // Name the repository - Purpose: Work there
    let code = world.folder.join("code");
    // Make a second commit - Purpose: Different files
    put(&code, "train.py", b"print(2)\n");
    // Commit it - Purpose: A second identifier
    git(&code, &["commit", "-q", "-am", "second"]);
    // Ask git to show the second whenever the first is named - Purpose: The trick
    git(&code, &["replace", &world.commit, &git(&code, &["rev-parse", "HEAD"])]);
    // Require the first commit still verified as itself - Purpose: Replacement is off
    assert_eq!(status(&verify(&world.folder).1, "code"), "verified");
}

// Test: a named pipe in place of a git object - Purpose: A repository may not make the tool wait forever
#[test]
// Define the test called a_named_pipe_in_the_git_folder_is_refused - Purpose: A repository may not make the tool wait forever
fn a_named_pipe_in_the_git_folder_is_refused() {
    // Build the world - Purpose: Start good
    let world = make_world("git_pipe");
    // Find a file object - Purpose: The one to replace
    let id = git(&world.folder.join("code"), &["rev-parse", "HEAD:train.py"]);
    // Name its file - Purpose: Where git stores it
    let file = world.folder.join("code/.git/objects").join(&id[..2]).join(&id[2..]);
    // Remove it - Purpose: Make room
    std::fs::remove_file(&file).unwrap();
    // Make a pipe there - Purpose: Opening it blocks until a writer appears
    assert!(std::process::Command::new("mkfifo").arg(&file).status().unwrap().success());
    // Require a prompt refusal - Purpose: Never a hang and never a pass
    assert_eq!(status(&verify(&world.folder).1, "code"), "missing_evidence");
    // Require the reason to say so - Purpose: Refused before git was started
    assert!(run(&world.folder, &["verify", "--model", "model.bin", "--record", "record.json"]).1.contains("special file"));
}

// Test: a repository that includes settings from elsewhere - Purpose: git may not be made to read outside the root
#[test]
// Define the test called a_git_setting_that_includes_another_file_is_refused - Purpose: git may not be made to read outside the root
fn a_git_setting_that_includes_another_file_is_refused() {
    // Build the world - Purpose: Start good
    let world = make_world("git_include");
    // Name a pipe outside the repository - Purpose: git would wait on it
    let pipe = scratch("git_include_outside").join("pipe");
    // Make it - Purpose: The bait
    assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());
    // Include it - Purpose: The attack
    put(&world.folder, "code/.git/config", format!("[core]\n\trepositoryformatversion = 0\n [Include]\n\tpath = {}\n", pipe.display()).as_bytes());
    // Require a prompt refusal - Purpose: Never a hang
    assert_eq!(status(&verify(&world.folder).1, "code"), "missing_evidence");
}
