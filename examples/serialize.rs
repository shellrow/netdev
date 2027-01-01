// Run with cargo run --example serialize --features serde.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let interface = netdev::default_interface()?;
    println!("{}", serde_json::to_string_pretty(&interface)?);
    Ok(())
}
