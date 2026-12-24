// Import the hash - Purpose: SHA-256 from the RustCrypto project
use sha2::{Digest, Sha256};
// Import reading - Purpose: Stream large files
use std::io::Read;
// Import path types - Purpose: Walk folders
use std::path::{Path, PathBuf};

// Define the constant called MAXIMUM_FILES - Purpose: Bound the work one folder can demand
const MAXIMUM_FILES: usize = 200_000;

// Define a function called directory_digest_hexadecimal with bytes - Purpose: One way to write a digest
pub fn directory_digest_hexadecimal(bytes: &[u8]) -> String { bytes.iter().map(|byte| format!("{byte:02x}")).collect() }

// Define a function called directory_digest_of_bytes with bytes - Purpose: Hash something already in memory
pub fn directory_digest_of_bytes(bytes: &[u8]) -> String { directory_digest_hexadecimal(&Sha256::digest(bytes)) }

// Define a function called file_digest_compute with a path - Purpose: Hash one file without loading it whole
pub fn file_digest_compute(path: &Path) -> Result<String, String> {
    // Conditional block: only ordinary files - Purpose: A pipe or device could block forever
    if !std::fs::metadata(path).map_err(|_| "the artifact was not found or cannot be read")?.is_file() { return Err("the location is not an ordinary file".into()); }
    // Open the file - Purpose: Read it in pieces
    let mut file = std::fs::File::open(path).map_err(|_| "the file cannot be opened")?;
    // Start the hash and the buffer - Purpose: Fixed memory use
    let (mut hasher, mut buffer) = (Sha256::new(), vec![0u8; 65536]);
    // Loop block: feed every piece - Purpose: Until the end of the file
    loop {
        // Read a piece - Purpose: Zero means the end
        let count = file.read(&mut buffer).map_err(|_| "the file cannot be read")?;
        // Stop at the end - Purpose: Done
        if count == 0 { break; }
        // Add the piece - Purpose: Update the hash
        hasher.update(&buffer[..count]);
    }
    // Return the digest - Purpose: Hexadecimal text
    Ok(directory_digest_hexadecimal(&hasher.finalize()))
}

// Define a function called directory_digest_of_listing with pairs - Purpose: The one listing rule shared by local and cloud folders
pub fn directory_digest_of_listing(mut entries: Vec<(String, String)>) -> Result<String, String> {
    // Conditional block: nothing is not evidence - Purpose: An emptied folder must not verify
    if entries.is_empty() { return Err("the folder holds no files".into()); }
    // Conditional block: line breaks would make the listing ambiguous - Purpose: Refuse such names
    if entries.iter().any(|(path, _)| path.contains(['\n', '\r'])) { return Err("a file name holds a line break".into()); }
    // Sort by the bytes of the path - Purpose: The same order on every machine
    entries.sort();
    // Build the listing - Purpose: Digest, two spaces, path, line end
    let listing: String = entries.iter().map(|(path, digest)| format!("{digest}  {path}\n")).collect();
    // Return its digest - Purpose: The folder digest
    Ok(directory_digest_of_bytes(listing.as_bytes()))
}

// Define a function called directory_digest_walk with the folders and a list - Purpose: Collect every file in one folder tree
fn directory_digest_walk(top: &Path, folder: &Path, root: &Path, found: &mut Vec<(String, PathBuf)>) -> Result<(), String> {
    // Loop block: visit every entry - Purpose: Order is fixed later by sorting
    for entry in std::fs::read_dir(folder).map_err(|_| "a folder cannot be read")? {
        // Read the entry - Purpose: Its path and kind
        let entry = entry.map_err(|_| "a folder cannot be read")?;
        // Learn the kind without following links - Purpose: Links need their own rule
        let kind = entry.file_type().map_err(|_| "a folder entry cannot be read")?;
        // Conditional block: descend into real folders - Purpose: Linked folders are refused below
        if kind.is_dir() { directory_digest_walk(top, &entry.path(), root, found)?; continue; }
        // Resolve a link - Purpose: It may only lead to a file inside the root
        let real = if kind.is_symlink() { entry.path().canonicalize().map_err(|_| "a symbolic link leads nowhere")? } else { entry.path() };
        // Conditional block: refuse links leaving the root - Purpose: A folder digest may not pull in outside files
        if kind.is_symlink() && !real.starts_with(root) { return Err("refused: a symbolic link leaves the root".into()); }
        // Conditional block: refuse linked folders and special files - Purpose: No loops and no blocking reads
        if !std::fs::metadata(&real).map_err(|_| "a file cannot be read")?.is_file() { return Err("refused: the folder holds a linked folder or a special file".into()); }
        // Build the relative name - Purpose: Text with forward slashes
        let name = entry.path().strip_prefix(top).ok().and_then(|path| path.to_str().map(String::from)).ok_or("a file name is not readable text")?;
        // Conditional block: bound the count - Purpose: Limit the work
        if found.len() >= MAXIMUM_FILES { return Err("the folder holds too many files".into()); }
        // Keep the file - Purpose: Hash it after the walk
        found.push((name, real));
    }
    // Report success - Purpose: Done
    Ok(())
}

// Define a function called directory_digest_compute with a folder and a root - Purpose: The digest of a whole folder
pub fn directory_digest_compute(folder: &Path, root: &Path) -> Result<String, String> {
    // Resolve both - Purpose: Compare real paths
    let (top, real_root) = (folder.canonicalize().map_err(|_| "the folder cannot be read")?, root.canonicalize().map_err(|_| "the root folder cannot be read")?);
    // Collect the files - Purpose: Names and real paths
    let mut found = Vec::new();
    // Walk the tree - Purpose: Fill the list
    directory_digest_walk(&top, &top, &real_root, &mut found)?;
    // Hash every file - Purpose: Build the pairs
    let entries = found.into_iter().map(|(name, path)| file_digest_compute(&path).map(|digest| (name, digest))).collect::<Result<Vec<_>, _>>()?;
    // Return the folder digest - Purpose: Apply the listing rule
    directory_digest_of_listing(entries)
}
