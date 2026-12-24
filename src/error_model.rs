// Define the enumeration called ErrorKind - Purpose: The four ways a run can fail
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// List the kinds - Purpose: Each maps to one exit code
pub enum ErrorKind { Configuration, Schema, Unreadable, Internal }

// Define the structure called ToolError - Purpose: One error type for the whole tool
#[derive(Debug, Clone)]
// List the fields - Purpose: A kind for the exit code and a plain message for the person
pub struct ToolError { pub kind: ErrorKind, pub message: String }

// Define the type called Outcome - Purpose: Shorten every signature
pub type Outcome<T> = Result<T, ToolError>;

// Define a function called error_model_configuration with a message - Purpose: A wrong setting
pub fn error_model_configuration(message: impl Into<String>) -> ToolError { ToolError { kind: ErrorKind::Configuration, message: message.into() } }

// Define a function called error_model_schema with a message - Purpose: A wrong document
pub fn error_model_schema(message: impl Into<String>) -> ToolError { ToolError { kind: ErrorKind::Schema, message: message.into() } }

// Define a function called error_model_unreadable with a message - Purpose: An input that cannot be read
pub fn error_model_unreadable(message: impl Into<String>) -> ToolError { ToolError { kind: ErrorKind::Unreadable, message: message.into() } }

// Define a function called error_model_internal with a message - Purpose: A fault of the program itself
pub fn error_model_internal(message: impl Into<String>) -> ToolError { ToolError { kind: ErrorKind::Internal, message: message.into() } }

// Define a function called error_model_exit_code with a kind - Purpose: The published exit codes
pub fn error_model_exit_code(kind: ErrorKind) -> i32 {
    // Conditional block: choose by kind - Purpose: One code per kind
    match kind {
        // Arm for documents and settings - Purpose: Exit code two
        ErrorKind::Configuration | ErrorKind::Schema => 2,
        // Arm for unreadable input - Purpose: Exit code three
        ErrorKind::Unreadable => 3,
        // Arm for internal faults - Purpose: Exit code four
        ErrorKind::Internal => 4,
    }
}
