use netdev::Interface;

// This consumer must compile both with and without another crate enabling gateway.
pub fn snapshot(mac: mac_addr::MacAddr, network: ipnet::Ipv4Net) -> Interface {
    Interface {
        name: "test0".into(),
        mac_addr: Some(mac),
        ipv4: vec![network],
        ..Interface::dummy()
    }
}

pub fn encode(row: &Interface) -> serde_json::Value {
    serde_json::to_value(row).unwrap()
}
