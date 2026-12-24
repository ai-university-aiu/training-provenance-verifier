// Import the answer types - Purpose: One outcome per repository
use crate::artifact_source::{CheckOutcome, CheckStatus};
// Import the collision-detecting SHA-1 and SHA-256 - Purpose: Established RustCrypto code recomputes git identifiers
use sha1_checked::Sha1;
// Import the hash trait - Purpose: Shared by both
use sha2::{Digest, Sha256};
// Import reading and writing - Purpose: Talk to git
use std::io::{BufRead, BufReader, Read, Write};
// Import path types - Purpose: Find the git folder
use std::path::{Path, PathBuf};
// Import the process types - Purpose: Run git without a shell
use std::process::{ChildStdin, ChildStdout, Command, Stdio};

// Define the constant called MAXIMUM_OBJECTS - Purpose: Bound the work one commit can demand
const MAXIMUM_OBJECTS: usize = 1_000_000;
// Define the constant called MAXIMUM_PARSED_BYTES - Purpose: Bound the memory for one commit or tree
const MAXIMUM_PARSED_BYTES: u64 = 64 * 1024 * 1024;

// Define the enumeration called Failure - Purpose: Absent evidence and wrong content are different answers
enum Failure { Missing(String), Wrong(String) }

// Define a function called git_objects_missing with a text - Purpose: Shorten the common failure
fn git_objects_missing(text: &str) -> Failure { Failure::Missing(text.into()) }

// Define a function called git_objects_refuse_links with a folder - Purpose: Nothing in the git folder may point elsewhere
fn git_objects_refuse_links(folder: &Path) -> Result<(), Failure> {
    // Loop block: visit every entry - Purpose: Find symbolic links at any depth
    for entry in std::fs::read_dir(folder).map_err(|_| git_objects_missing("the git folder cannot be read"))? {
        // Read the entry - Purpose: Its kind
        let entry = entry.map_err(|_| git_objects_missing("the git folder cannot be read"))?;
        // Learn the kind - Purpose: Without following links
        let kind = entry.file_type().map_err(|_| git_objects_missing("the git folder cannot be read"))?;
        // Conditional block: a link is refused - Purpose: It could leave the root
        if kind.is_symlink() { return Err(git_objects_missing("refused: the git folder holds a symbolic link")); }
        // Conditional block: a pipe or device is refused - Purpose: git could wait on it forever
        if !kind.is_dir() && !kind.is_file() { return Err(git_objects_missing("refused: the git folder holds a special file")); }
        // Conditional block: descend - Purpose: Check below
        if kind.is_dir() { git_objects_refuse_links(&entry.path())?; }
    }
    // Report success - Purpose: No links
    Ok(())
}

// Define a function called git_objects_folder with a repository - Purpose: Find the git folder and refuse borrowing
fn git_objects_folder(repository: &Path) -> Result<PathBuf, Failure> {
    // Choose the folder - Purpose: A working copy holds .git and a bare repository is the folder itself
    let folder = if repository.join(".git").symlink_metadata().is_ok() { repository.join(".git") } else { repository.to_path_buf() };
    // Conditional block: require a real git folder - Purpose: A pointer file would lead elsewhere
    if !folder.symlink_metadata().is_ok_and(|data| data.is_dir()) || !folder.join("HEAD").is_file() || !folder.join("objects").is_dir() { return Err(git_objects_missing("the location is not a git repository folder")); }
    // Loop block: check each borrowing pointer - Purpose: Objects may not come from outside
    for pointer in ["commondir", "objects/info/alternates", "objects/info/http-alternates"] {
        // Conditional block: refuse it - Purpose: Borrowed objects leave the root
        if folder.join(pointer).symlink_metadata().is_ok() { return Err(git_objects_missing("refused: the git folder borrows from another place")); }
    }
    // Refuse symbolic links and special files - Purpose: Same reason
    git_objects_refuse_links(&folder)?;
    // Loop block: check both settings files git may read - Purpose: An include can name any file on the machine
    for name in ["config", "config.worktree"] {
        // Read the text - Purpose: An absent file includes nothing
        let text = std::fs::read(folder.join(name)).map(|bytes| String::from_utf8_lossy(&bytes).to_ascii_lowercase()).unwrap_or_default();
        // Conditional block: refuse include sections - Purpose: git would read a file outside the root
        if text.split('[').skip(1).any(|section| section.trim_start().starts_with("include")) { return Err(git_objects_missing("refused: the git settings include another file")); }
    }
    // Return the folder - Purpose: Safe to hand to git
    Ok(folder)
}

// Define the enumeration called Hasher - Purpose: git uses either identifier form
enum Hasher { Short(Box<Sha1>), Long(Sha256) }

// Implement the two steps - Purpose: Feed and finish
impl Hasher {
    // Define a function called add with bytes - Purpose: Update whichever hash is in use
    fn add(&mut self, bytes: &[u8]) { match self { Hasher::Short(hash) => sha1_checked::Digest::update(&mut **hash, bytes), Hasher::Long(hash) => hash.update(bytes) } }
    // Define a function called finish - Purpose: The identifier, or nothing when a SHA-1 collision attack is detected
    fn finish(self) -> Option<String> {
        // Conditional block: choose by form - Purpose: Only SHA-1 can report a collision
        match self {
            // Arm for SHA-1 - Purpose: Refuse a detected attack
            Hasher::Short(hash) => { let result = hash.try_finalize(); (!result.has_collision()).then(|| crate::directory_digest::directory_digest_hexadecimal(result.hash())) }
            // Arm for SHA-256 - Purpose: Plain digest
            Hasher::Long(hash) => Some(crate::directory_digest::directory_digest_hexadecimal(&hash.finalize())),
        }
    }
}

// Define a function called git_objects_read with the pipes and an identifier - Purpose: Read one object and prove its content
fn git_objects_read(input: &mut ChildStdin, output: &mut BufReader<ChildStdout>, identifier: &str, keep: &str) -> Result<Vec<u8>, Failure> {
    // Ask git - Purpose: One identifier per line
    writeln!(input, "{identifier}").and_then(|_| input.flush()).map_err(|_| git_objects_missing("git stopped while reading objects"))?;
    // Read the answer line - Purpose: Identifier, kind and size
    let mut header = String::new();
    // Fill it - Purpose: An empty line means git stopped
    output.read_line(&mut header).map_err(|_| git_objects_missing("git stopped while reading objects"))?;
    // Split it - Purpose: Three words are expected
    let words: Vec<&str> = header.split_whitespace().collect();
    // Conditional block: anything else means no object - Purpose: Absent or damaged beyond reading
    let [_, kind, size] = words[..] else { return Err(git_objects_missing("git could not read an object of the commit")) };
    // Read the size - Purpose: Needed to read exactly that much
    let size: u64 = size.parse().map_err(|_| git_objects_missing("git gave an unreadable answer"))?;
    // Conditional block: the object must be the expected kind - Purpose: A tag or wrong kind is not the named thing
    if !kind.eq(keep) { return Err(Failure::Wrong(format!("an object is a {kind} where a {keep} was expected"))); }
    // Conditional block: bound what is kept in memory - Purpose: Commits and trees are parsed
    if keep != "blob" && size > MAXIMUM_PARSED_BYTES { return Err(git_objects_missing("a commit or tree object is too large")); }
    // Start the hash - Purpose: The identifier length chooses the form
    let mut hasher = if identifier.len() == 40 { Hasher::Short(Box::new(<Sha1 as sha1_checked::Digest>::new())) } else { Hasher::Long(Sha256::new()) };
    // Add git's object header - Purpose: Identifiers cover kind and size
    hasher.add(format!("{kind} {size}\0").as_bytes());
    // Prepare to stream - Purpose: File contents are not kept
    let (mut content, mut buffer, mut left) = (Vec::new(), vec![0u8; 65536], size);
    // Loop block: read the content - Purpose: Exactly the stated number of bytes
    while left > 0 {
        // Read a piece - Purpose: Never past the object
        let count = output.read(&mut buffer[..left.min(65536) as usize]).map_err(|_| git_objects_missing("git stopped while reading objects"))?;
        // Conditional block: early end - Purpose: git died
        if count == 0 { return Err(git_objects_missing("git stopped while reading objects")); }
        // Hash the piece - Purpose: Recompute the identifier
        hasher.add(&buffer[..count]);
        // Keep parsed kinds - Purpose: Commits and trees name more objects
        if keep != "blob" { content.extend_from_slice(&buffer[..count]); }
        // Count down - Purpose: Know when to stop
        left -= count as u64;
    }
    // Read the closing line break - Purpose: Ready for the next answer
    output.read_exact(&mut buffer[..1]).map_err(|_| git_objects_missing("git stopped while reading objects"))?;
    // Conditional block: compare identifiers - Purpose: git's answer is never trusted alone
    if hasher.finish().as_deref() != Some(identifier) { return Err(Failure::Wrong("an object's content does not match its identifier".into())); }
    // Return the content - Purpose: For parsing
    Ok(content)
}

// Define a function called git_objects_tree_entries with tree bytes and an identifier width - Purpose: List what a tree names
fn git_objects_tree_entries(mut tree: &[u8], width: usize) -> Result<Vec<(String, &'static str)>, Failure> {
    // Start the list - Purpose: Identifier and expected kind
    let mut entries = Vec::new();
    // Loop block: read entry after entry - Purpose: Mode, space, name, zero byte, raw identifier
    while !tree.is_empty() {
        // Find the zero byte - Purpose: It ends the name
        let end = tree.iter().position(|byte| *byte == 0).filter(|end| end + 1 + width <= tree.len()).ok_or_else(|| Failure::Wrong("a tree object is malformed".into()))?;
        // Conditional block: skip submodules - Purpose: Their commits live in other repositories
        if !tree.starts_with(b"160000 ") { entries.push((crate::directory_digest::directory_digest_hexadecimal(&tree[end + 1..end + 1 + width]), if tree.starts_with(b"40000 ") { "tree" } else { "blob" })); }
        // Move on - Purpose: Next entry
        tree = &tree[end + 1 + width..];
    }
    // Return the list - Purpose: Done
    Ok(entries)
}

// Define a function called git_objects_walk with the pipes and a commit - Purpose: Prove the commit and every file of its snapshot
fn git_objects_walk(input: &mut ChildStdin, output: &mut BufReader<ChildStdout>, commit: &str) -> Result<usize, Failure> {
    // Read the commit - Purpose: The named thing itself
    let body = git_objects_read(input, output, commit, "commit")?;
    // Find its tree - Purpose: The first line names it
    let tree = std::str::from_utf8(&body).ok().and_then(|text| text.lines().next()).and_then(|line| line.strip_prefix("tree ")).filter(|tree| tree.len() == commit.len() && tree.bytes().all(|byte| byte.is_ascii_hexdigit())).ok_or_else(|| Failure::Wrong("the commit object is malformed".into()))?.to_string();
    // Start the work list - Purpose: Visit each object once
    let (mut pending, mut seen) = (vec![(tree, "tree")], std::collections::HashSet::new());
    // Loop block: visit everything - Purpose: Until no object is left
    while let Some((identifier, kind)) = pending.pop() {
        // Conditional block: skip repeats - Purpose: Identical files share one object
        if !seen.insert((identifier.clone(), kind)) { continue; }
        // Conditional block: bound the count - Purpose: Limit the work
        if seen.len() > MAXIMUM_OBJECTS { return Err(git_objects_missing("the commit holds too many objects")); }
        // Read and prove it - Purpose: Recompute its identifier
        let content = git_objects_read(input, output, &identifier, kind)?;
        // Conditional block: trees name more objects - Purpose: Continue the walk
        if kind == "tree" { pending.extend(git_objects_tree_entries(&content, commit.len() / 2)?); }
    }
    // Return how many objects were proved - Purpose: Shown in the report
    Ok(seen.len() + 1)
}

// Define a function called git_objects_run with a repository and a commit - Purpose: Start git safely and walk
fn git_objects_run(repository: &Path, commit: &str) -> Result<usize, Failure> {
    // Check the folder first - Purpose: Before git reads anything
    let folder = git_objects_folder(repository)?;
    // Build the command - Purpose: No shell and replacement objects off
    let mut command = Command::new("git");
    // Loop block: remove inherited git variables - Purpose: They could redirect git elsewhere
    for (name, _) in std::env::vars_os() { if name.to_string_lossy().starts_with("GIT_") { command.env_remove(name); } }
    // Set the arguments - Purpose: Batch reading of objects
    command.arg("--git-dir").arg(&folder).args(["--no-replace-objects", "cat-file", "--batch"]);
    // Set the safety variables - Purpose: No outside settings, no lazy fetch, no network protocol
    command.env("GIT_CONFIG_NOSYSTEM", "1").env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_NO_REPLACE_OBJECTS", "1").env("GIT_NO_LAZY_FETCH", "1").env("GIT_ALLOW_PROTOCOL", "none").env("GIT_TERMINAL_PROMPT", "0");
    // Start it - Purpose: Pipes for questions and answers
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_| git_objects_missing("the git program could not be started"))?;
    // Take the pipes - Purpose: One for each direction
    let (Some(mut input), Some(output)) = (child.stdin.take(), child.stdout.take()) else { return Err(git_objects_missing("git gave no pipes")) };
    // Walk the commit - Purpose: The check itself
    let result = git_objects_walk(&mut input, &mut BufReader::new(output), commit);
    // Stop git - Purpose: It is the process this function started
    let _ = child.kill();
    // Collect it - Purpose: No leftover process
    let _ = child.wait();
    // Return the result - Purpose: Done
    result
}

// Define a function called git_objects_verify with a repository and a commit - Purpose: Turn the walk into an outcome
pub fn git_objects_verify(repository: &Path, commit: &str) -> CheckOutcome {
    // Conditional block: choose by result - Purpose: Three answers
    match git_objects_run(repository, commit) {
        // Arm for success - Purpose: Say how much was proved
        Ok(count) => CheckOutcome { status: CheckStatus::Verified, computed: Some(format!("git_commit:{commit}")), detail: format!("{count} git objects re-hashed") },
        // Arm for absent evidence - Purpose: Never a pass
        Err(Failure::Missing(detail)) => CheckOutcome { status: CheckStatus::MissingEvidence, computed: None, detail },
        // Arm for wrong content - Purpose: A finding
        Err(Failure::Wrong(detail)) => CheckOutcome { status: CheckStatus::Mismatch, computed: None, detail },
    }
}
