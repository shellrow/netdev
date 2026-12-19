#[test]
fn gateway_fields_reach_the_serde_only_consumer() {
    let network: netdev::ipnet::Ipv4Net = "192.0.2.9/24".parse().unwrap();
    let mut row: netdev::Interface = minimal_consumer::snapshot(netdev::MacAddr::zero(), network);
    row.default = true;
    row.dns_servers.push("192.0.2.53".parse().unwrap());
    let json = minimal_consumer::encode(&row);
    assert_eq!(json["name"], "test0");
    assert_eq!(json["ipv4"][0], "192.0.2.9/24");
    assert_eq!(json["default"], true);
    assert_eq!(json["dns_servers"][0], "192.0.2.53");
    assert!(json.get("gateway").unwrap().is_null());
}
