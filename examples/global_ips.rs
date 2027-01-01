fn main() -> Result<(), netdev::DefaultRouteError> {
    let interface = netdev::default_interface()?;
    let addresses = interface.global_ip_addrs();
    if addresses.is_empty() {
        println!("No global addresses on {}", interface.name);
    }
    for address in addresses {
        println!("{}: {address}", interface.name);
    }
    Ok(())
}
