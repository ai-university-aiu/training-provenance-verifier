// Import the reading traits - Purpose: Walk a document without building it first
use serde::de::{DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
// Import the value type - Purpose: The result of a good read
use serde_json::{Map, Value};

// Define the structure called Strict - Purpose: A reader that builds a value and refuses a repeated key
struct Strict;

// Implement the seed - Purpose: Use the same rule at every depth
impl<'de> DeserializeSeed<'de> for Strict {
    // Name the result - Purpose: An ordinary JSON value
    type Value = Value;
    // Define reading - Purpose: Ask for whatever comes next
    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> { deserializer.deserialize_any(self) }
}

// Implement the visitor - Purpose: One arm for each JSON kind
impl<'de> Visitor<'de> for Strict {
    // Name the result - Purpose: An ordinary JSON value
    type Value = Value;
    // Define the expectation text - Purpose: Used in error messages
    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { formatter.write_str("a JSON value") }
    // Define booleans - Purpose: Keep the value
    fn visit_bool<E>(self, value: bool) -> Result<Value, E> { Ok(Value::Bool(value)) }
    // Define negative whole numbers - Purpose: Keep the value
    fn visit_i64<E>(self, value: i64) -> Result<Value, E> { Ok(Value::from(value)) }
    // Define positive whole numbers - Purpose: Keep the value
    fn visit_u64<E>(self, value: u64) -> Result<Value, E> { Ok(Value::from(value)) }
    // Define decimals - Purpose: Keep the value
    fn visit_f64<E>(self, value: f64) -> Result<Value, E> { Ok(Value::from(value)) }
    // Define text - Purpose: Keep the value
    fn visit_str<E>(self, value: &str) -> Result<Value, E> { Ok(Value::from(value)) }
    // Define null - Purpose: Keep the value
    fn visit_unit<E>(self) -> Result<Value, E> { Ok(Value::Null) }
    // Define lists - Purpose: Read each item strictly
    fn visit_seq<A: SeqAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        // Start the list - Purpose: Collect items
        let mut items = Vec::new();
        // Loop block: read every item - Purpose: Same rule inside lists
        while let Some(item) = access.next_element_seed(Strict)? { items.push(item); }
        // Return the list - Purpose: Done
        Ok(Value::Array(items))
    }
    // Define objects - Purpose: The place a key can repeat
    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        // Start the object - Purpose: Collect pairs
        let mut object = Map::new();
        // Loop block: read every pair - Purpose: Stop at a repeated key
        while let Some(key) = access.next_key::<String>()? {
            // Conditional block: a repeat is refused - Purpose: Two readers could pick different values
            if object.contains_key(&key) { return Err(serde::de::Error::custom(format!("the key {key:?} is repeated"))); }
            // Read the value - Purpose: Strictly as well
            let value = access.next_value_seed(Strict)?;
            // Keep the pair - Purpose: Build the object
            object.insert(key, value);
        }
        // Return the object - Purpose: Done
        Ok(Value::Object(object))
    }
}

// Define a function called strict_json_parse with bytes - Purpose: Parse one whole document, refusing repeats and trailing text
pub fn strict_json_parse(bytes: &[u8]) -> Result<Value, String> {
    // Start the reader - Purpose: It also limits nesting depth
    let mut reader = serde_json::Deserializer::from_slice(bytes);
    // Read the value - Purpose: Apply the strict rule
    let value = Strict.deserialize(&mut reader).map_err(|error| error.to_string())?;
    // Require the end - Purpose: Text after the document is refused
    reader.end().map_err(|error| error.to_string())?;
    // Return the value - Purpose: Done
    Ok(value)
}
