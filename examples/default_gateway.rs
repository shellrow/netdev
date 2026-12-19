// This example shows how to get the default gateway and its properties.

fn main() {
    match netdev::default_gateway() {
        Ok(gateway) => {
            println!("Default Gateway");
            println!("\tMAC Address: {}", gateway.mac_addr);
            println!("\tIPv4: {:?}", gateway.ipv4);
            println!("\tIPv6: {:?}", gateway.ipv6);
        }
        Err(netdev::DefaultRouteError::GatewayUnavailable) => {
            println!("The default interface has no gateway information.");
        }
        Err(e) => {
            eprintln!("Default gateway lookup failed: {e}");
        }
    }
}
