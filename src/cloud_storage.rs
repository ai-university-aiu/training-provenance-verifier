// Import the reader seam - Purpose: This adapter implements it
use crate::artifact_source::ObjectReader;
// Import the digest rules - Purpose: Same listing rule as local folders
use crate::directory_digest::{directory_digest_hexadecimal, directory_digest_of_listing};
// Import the error helper - Purpose: A runtime that cannot start is internal
use crate::error_model::{error_model_internal, error_model_unreadable, Outcome};
// Import the address parser - Purpose: Split the location
use crate::location::{location_parse_cloud, CloudAddress};
// Import the stream helpers - Purpose: Read objects in pieces and collect listings
use futures::{StreamExt, TryStreamExt};
// Import the store pieces - Purpose: One open interface for all three platforms
use object_store::{aws::AmazonS3Builder, azure::MicrosoftAzureBuilder, gcp::GoogleCloudStorageBuilder, path::Path as ObjectPath, ObjectStore, ObjectStoreExt};
// Import the hash - Purpose: SHA-256
use sha2::{Digest, Sha256};
// Import shared pointers - Purpose: Stores are shared
use std::sync::Arc;

// Define the constant called MAXIMUM_OBJECTS - Purpose: Bound one folder
const MAXIMUM_OBJECTS: usize = 200_000;

// Define the type called StoreFactory - Purpose: The seam where tests give a simulated store
pub type StoreFactory = Box<dyn Fn(&CloudAddress) -> Outcome<Arc<dyn ObjectStore>>>;

// Define a function called cloud_storage_google_emulator with a builder - Purpose: Honor the standard local emulator variable
fn cloud_storage_google_emulator(builder: GoogleCloudStorageBuilder) -> GoogleCloudStorageBuilder {
    // Read the variable - Purpose: For local look-alikes only
    let host = std::env::var("STORAGE_EMULATOR_HOST").unwrap_or_default();
    // Conditional block: not set - Purpose: Use the real service
    if host.trim().is_empty() { return builder; }
    // Add a scheme when absent - Purpose: A bare host and port is usual
    let base = if host.contains("://") { host.trim().to_string() } else { format!("http://{}", host.trim()) };
    // Build a placeholder credential - Purpose: Not a secret; it stops a search for a real one
    let placeholder: object_store::gcp::GcpCredentialProvider = Arc::new(object_store::StaticCredentialProvider::new(object_store::gcp::GcpCredential { bearer: "local-emulator-placeholder".to_string() }));
    // Point at the emulator - Purpose: Unsigned requests
    builder.with_base_url(&base).with_skip_signature(true).with_credentials(placeholder).with_client_options(object_store::ClientOptions::new().with_allow_http(true))
}

// Define a function called cloud_storage_open with an address - Purpose: Open the platform's store with its standard credential search
fn cloud_storage_open(address: &CloudAddress) -> Outcome<Arc<dyn ObjectStore>> {
    // Name the failure - Purpose: The library text is not copied because it could name a credential file
    let failed = || error_model_unreadable(format!("the {} store for {} could not be set up; check the standard credentials and settings", address.scheme, address.container));
    // Conditional block: choose by scheme - Purpose: One arm per platform
    Ok(match address.scheme {
        // Arm for Google Cloud - Purpose: gs addresses
        "gs" => Arc::new(cloud_storage_google_emulator(GoogleCloudStorageBuilder::from_env()).with_bucket_name(&address.container).build().map_err(|_| failed())?),
        // Arm for Amazon - Purpose: s3 addresses
        "s3" => Arc::new(AmazonS3Builder::from_env().with_bucket_name(&address.container).build().map_err(|_| failed())?),
        // Arm for Azure - Purpose: abfss addresses, an account in the address wins
        _ => { let mut builder = MicrosoftAzureBuilder::from_env().with_container_name(&address.container); if !address.account.is_empty() { builder = builder.with_account(&address.account); } Arc::new(builder.build().map_err(|_| failed())?) }
    })
}

// Define a function called cloud_storage_reason with a store error - Purpose: A plain reason that carries no address or token
fn cloud_storage_reason(error: object_store::Error) -> String {
    // Conditional block: choose by kind - Purpose: Three reasons are enough
    match error { object_store::Error::NotFound { .. } => "the object was not found", object_store::Error::PermissionDenied { .. } | object_store::Error::Unauthenticated { .. } => "access was denied or credentials are missing", _ => "the store could not be reached or refused the request" }.to_string()
}

// Define the structure called CloudStorage - Purpose: The adapter for all three platforms
pub struct CloudStorage { factory: StoreFactory, runtime: tokio::runtime::Runtime }

// Implement the helpers - Purpose: Keep the trait short
impl CloudStorage {
    // Define a function called cloud_storage_new with a factory - Purpose: Build the adapter and its small runtime
    pub fn cloud_storage_new(factory: StoreFactory) -> Outcome<CloudStorage> {
        // Build the runtime - Purpose: One thread
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_| error_model_internal("the runtime for cloud storage could not be started"))?;
        // Return the adapter - Purpose: Done
        Ok(CloudStorage { factory, runtime })
    }

    // Define a function called cloud_storage_from_environment - Purpose: The real platforms
    pub fn cloud_storage_from_environment() -> Outcome<CloudStorage> { CloudStorage::cloud_storage_new(Box::new(cloud_storage_open)) }

    // Define a function called cloud_storage_target with a location - Purpose: Parse and open
    fn cloud_storage_target(&self, location: &str) -> Result<(Arc<dyn ObjectStore>, String), String> {
        // Parse the address - Purpose: Refuse odd forms
        let address = location_parse_cloud(location)?;
        // Open the store - Purpose: Through the factory
        let store = (self.factory)(&address).map_err(|error| error.message)?;
        // Return both - Purpose: Done
        Ok((store, address.path))
    }

    // Define a function called cloud_storage_hash with a store and a path - Purpose: Hash one object in pieces
    fn cloud_storage_hash(&self, store: &Arc<dyn ObjectStore>, path: &ObjectPath) -> Result<String, String> {
        // Run the reading - Purpose: Block until the stream ends
        self.runtime.block_on(async {
            // Ask for the object - Purpose: As a stream
            let mut stream = store.get(path).await.map_err(cloud_storage_reason)?.into_stream();
            // Start the hash - Purpose: SHA-256
            let mut hasher = Sha256::new();
            // Loop block: feed every piece - Purpose: Large objects stay out of memory
            while let Some(piece) = stream.next().await { hasher.update(&piece.map_err(cloud_storage_reason)?); }
            // Return the digest - Purpose: Hexadecimal
            Ok(directory_digest_hexadecimal(&hasher.finalize()))
        })
    }
}

// Implement the seam - Purpose: The core's three needs
impl ObjectReader for CloudStorage {
    // Define hashing one object - Purpose: The file rule
    fn object_reader_file_digest(&self, location: &str) -> Result<String, String> {
        // Open and locate - Purpose: Prepare
        let (store, path) = self.cloud_storage_target(location)?;
        // Hash it - Purpose: Streamed
        self.cloud_storage_hash(&store, &ObjectPath::parse(&path).map_err(|_| "the path is not accepted by the store")?)
    }

    // Define hashing a folder - Purpose: The listing rule
    fn object_reader_directory_digest(&self, location: &str) -> Result<String, String> {
        // Open and locate - Purpose: Prepare
        let (store, path) = self.cloud_storage_target(location)?;
        // Build the prefix - Purpose: An empty path lists the container
        let prefix = if path.is_empty() { None } else { Some(ObjectPath::parse(&path).map_err(|_| "the path is not accepted by the store")?) };
        // List the objects - Purpose: Whole segments only, so a neighbour with a similar name is left out
        let listed: Vec<_> = self.runtime.block_on(store.list(prefix.as_ref()).take(MAXIMUM_OBJECTS + 1).try_collect()).map_err(cloud_storage_reason)?;
        // Conditional block: too many - Purpose: Bound the work
        if listed.len() > MAXIMUM_OBJECTS { return Err("the folder holds too many objects".into()); }
        // Name the start to remove - Purpose: Listing names are relative to the folder
        let start = if path.is_empty() { String::new() } else { format!("{path}/") };
        // Hash every object - Purpose: Pairs of relative name and digest
        let entries = listed.iter().filter_map(|meta| meta.location.as_ref().strip_prefix(&start).map(|name| (name.to_string(), meta))).map(|(name, meta)| self.cloud_storage_hash(&store, &meta.location).map(|digest| (name, digest))).collect::<Result<Vec<_>, _>>()?;
        // Apply the listing rule - Purpose: Same answer as a local folder
        directory_digest_of_listing(entries)
    }

    // Define reading a small document - Purpose: With a size limit
    fn object_reader_read(&self, location: &str, limit: u64) -> Result<Vec<u8>, String> {
        // Open and locate - Purpose: Prepare
        let (store, path) = self.cloud_storage_target(location)?;
        // Parse the path - Purpose: The store's own type
        let path = ObjectPath::parse(&path).map_err(|_| "the path is not accepted by the store")?;
        // Run the reading - Purpose: Stop as soon as the limit is passed
        self.runtime.block_on(async {
            // Ask for the object - Purpose: As a stream
            let mut stream = store.get(&path).await.map_err(cloud_storage_reason)?.into_stream();
            // Collect the pieces - Purpose: In memory
            let mut bytes = Vec::new();
            // Loop block: add each piece - Purpose: Bounded
            while let Some(piece) = stream.next().await {
                // Add it - Purpose: Grow the buffer
                bytes.extend_from_slice(&piece.map_err(cloud_storage_reason)?);
                // Conditional block: too large - Purpose: Refuse
                if bytes.len() as u64 > limit { return Err("the document is larger than the limit".to_string()); }
            }
            // Return the bytes - Purpose: Done
            Ok(bytes)
        })
    }
}
