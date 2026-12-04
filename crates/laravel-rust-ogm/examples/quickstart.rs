//! Quick start example for `laravel-rust-ogm`.

use laravel_rust_ogm::{Ogm, digits_are_valid, is_valid, is_valid_structured};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Parse any common input form.
    let ogm = Ogm::parse("+++090/9337/55493+++")?;
    println!("Parsed: {} (digits: {})", ogm, ogm.digits());

    // Generate a new random OGM or one with a fixed prefix (up to 10 digits).
    let random = Ogm::generate();
    let prefixed = Ogm::generate_with_prefix("2026")?;
    println!("Random:   {random}");
    println!("Prefixed: {prefixed}");

    // Validate using the top-level helpers.
    assert!(is_valid("090/9337/55493"));
    assert!(is_valid_structured("***090/9337/55493***"));
    assert!(digits_are_valid("090933755493"));

    Ok(())
}
