#![deny(warnings)]

use netdev::Interface;

pub fn first_up() -> Option<Interface> {
    netdev::interfaces().find(|row| row.is_up())
}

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

#[test]
fn mac_addresses_round_trip_through_both_public_models() {
    let mac = mac_addr::MacAddr::try_from_hex_format("02:00:00:00:00:AB").unwrap();
    let row = snapshot(mac, "192.0.2.9/24".parse().unwrap());
    let json = encode(&row);
    assert_eq!(json["mac_addr"], "02:00:00:00:00:ab");
    let decoded: Interface = serde_json::from_value(json).unwrap();
    let address: netdev::prelude::MacAddr = decoded.mac_addr.unwrap();
    assert_eq!(address, mac);

    let mut device = netdev::NetworkDevice::new();
    device.mac_addr = address;
    let json = serde_json::to_value(&device).unwrap();
    assert_eq!(json["mac_addr"], "02:00:00:00:00:ab");
    let decoded: netdev::NetworkDevice = serde_json::from_value(json).unwrap();
    let direct: mac_addr::MacAddr = decoded.mac_addr;
    assert_eq!(direct, mac);
}
