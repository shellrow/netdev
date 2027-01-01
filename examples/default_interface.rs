use netdev::DefaultRouteError;

fn main() -> Result<(), DefaultRouteError> {
    let interface = netdev::default_interface()?;
    println!(
        "Default interface: {} ({})",
        interface.name, interface.index
    );
    println!("Addresses: {:?}", interface.ip_addrs_with_prefix());
    println!("DNS servers: {:?}", interface.dns_servers);

    // Read the gateway from the same snapshot, even if the network changes.
    match interface.gateway {
        Some(gateway) => {
            println!("IPv4 gateways: {:?}", gateway.ipv4);
            println!("IPv6 gateways: {:?}", gateway.ipv6);
        }
        None => println!("No gateway information for this interface."),
    }

    Ok(())
}
