// Define a function called main - Purpose: Run the command line and exit with its code
fn main() {
    // Collect the arguments - Purpose: Including the program name
    let arguments: Vec<std::ffi::OsString> = std::env::args_os().collect();
    // Run and catch a panic - Purpose: A fault of the program is exit code four, not a crash code
    let code = std::panic::catch_unwind(|| training_provenance_verifier::command_line::command_line_run(arguments)).unwrap_or(4);
    // Exit - Purpose: Hand the code to the caller
    std::process::exit(code);
}
