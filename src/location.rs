// Import path types - Purpose: Local confinement
use std::path::{Component, Path, PathBuf};

// Define the structure called CloudAddress - Purpose: The parts of a cloud location
#[derive(Debug, PartialEq, Eq)]
// List the parts - Purpose: Scheme, container, optional account and object path
pub struct CloudAddress { pub scheme: &'static str, pub container: String, pub account: String, pub path: String }

// Define a function called location_is_cloud with a text - Purpose: Tell the two families apart
pub fn location_is_cloud(location: &str) -> bool { ["gs://", "s3://", "abfss://"].iter().any(|scheme| location.starts_with(scheme)) }

// Define a function called location_parse_cloud with a text - Purpose: Split a cloud location
pub fn location_parse_cloud(location: &str) -> Result<CloudAddress, String> {
    // Find the scheme - Purpose: Only three forms exist
    let scheme = ["gs", "s3", "abfss"].into_iter().find(|name| location.starts_with(&format!("{name}://"))).ok_or("not a cloud location")?;
    // Split authority and path - Purpose: The first slash ends the container part
    let (authority, path) = location[scheme.len() + 3..].split_once('/').unwrap_or((&location[scheme.len() + 3..], ""));
    // Split an Azure account - Purpose: The form container at account dot host
    let (container, account) = authority.split_once('@').map(|(first, host)| (first, host.split('.').next().unwrap_or(""))).unwrap_or((authority, ""));
    // Drop one trailing slash - Purpose: Folder forms may end with it
    let path = path.strip_suffix('/').unwrap_or(path);
    // Conditional block: refuse empty names and dot segments - Purpose: Never guess what they mean
    if container.is_empty() || (!path.is_empty() && path.split('/').any(|part| part.is_empty() || part == "." || part == "..")) { return Err("the cloud location has an empty or dotted part".into()); }
    // Return the parts - Purpose: Done
    Ok(CloudAddress { scheme, container: container.into(), account: account.into(), path: path.into() })
}

// Define a function called location_resolve_local with a root and a location - Purpose: A record may only name things inside the root
pub fn location_resolve_local(root: &Path, location: &str) -> Result<PathBuf, String> {
    // Read the path - Purpose: Inspect its parts
    let relative = Path::new(location);
    // Conditional block: refuse absolute paths and parent steps - Purpose: They leave the root by construction
    if location.is_empty() || relative.components().any(|part| !matches!(part, Component::Normal(_) | Component::CurDir)) { return Err("refused: the location must be a relative path without parent steps".into()); }
    // Resolve the root - Purpose: Compare real paths
    let real_root = root.canonicalize().map_err(|_| "the root folder cannot be read".to_string())?;
    // Resolve the target - Purpose: Follow symbolic links before judging
    let real = real_root.join(relative).canonicalize().map_err(|_| "the artifact was not found or cannot be read".to_string())?;
    // Conditional block: a link that leads outside - Purpose: Refuse it
    if !real.starts_with(&real_root) { return Err("refused: the location resolves outside the root".into()); }
    // Return the path - Purpose: Safe to read
    Ok(real)
}
