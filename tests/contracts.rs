//! Compatibility checks from outside the crate, including the original import paths.

use netdev::interface::ipv6_addr_flags::Ipv6AddrFlags;
use netdev::net::db::oui;
use netdev::prelude::*;
use std::net::IpAddr;
use std::time::{Duration, SystemTime};

// A legacy request must activate the same cfg as the preferred spelling.
#[cfg(feature = "android-extra")]
const _: () = assert!(cfg!(feature = "android-jni"));
#[cfg(feature = "apple-wifi-extra")]
const _: () = assert!(cfg!(feature = "macos-wifi-tx-rate"));
#[cfg(feature = "apple-system-configuration-extra")]
const _: () = assert!(cfg!(feature = "macos-sc-bindings"));

// Use function pointers so that these checks never depend on the host's routes.
const _: fn() -> netdev::Interfaces = netdev::interface::interfaces;
const _: fn() -> netdev::interface::Interfaces = netdev::interfaces;
const _: fn(&mut Vec<Interface>) = netdev::interfaces_into;
const _: fn(&mut Vec<Interface>) = netdev::interface::interfaces_into;
const _: fn(&Interface) -> Vec<IpAddr> = Interface::ip_addrs;
const _: fn(&Interface) -> Vec<IpNet> = Interface::ip_addrs_with_prefix;
const _: fn(&mut Interface) -> std::io::Result<()> = Interface::update_stats;
const _: fn(&mut Interface) = Interface::update_oper_state;
const _: fn(&str) -> OperState = netdev::interface::state::operstate;
const _: &[&str] = oui::KNOWN_VM_MAC_PREFIXES;
const _: &[&str] = oui::KNOWN_LOOPBACK_MAC_ADDRESSES;
const _: fn(&MacAddr) -> bool = oui::is_virtual_mac;
const _: fn(&MacAddr) -> bool = oui::is_known_loopback_mac;

#[allow(deprecated)]
mod legacy_enumeration {
    use super::*;

    const _: fn() -> Vec<Interface> = netdev::get_interfaces;
    const _: fn() -> Vec<netdev::Interface> = netdev::interface::get_interfaces;
    const _: fn() -> Vec<netdev::interface::interface::Interface> = get_interfaces;
}

#[test]
fn interfaces_is_an_owned_exact_double_ended_iterator() {
    fn check<I>()
    where
        I: Iterator<Item = Interface>
            + ExactSizeIterator
            + DoubleEndedIterator
            + std::iter::FusedIterator
            + Send
            + Sync
            + Unpin
            + 'static,
    {
    }

    check::<netdev::Interfaces>();
}

// Standalone Android tests have no application context for JNI.
#[cfg(not(all(target_os = "android", feature = "android-jni")))]
#[test]
fn interfaces_into_replaces_rows_and_reuses_sufficient_capacity() {
    let mut rows = Vec::with_capacity(32);
    for _ in 0..2 {
        // A native interface name cannot contain an embedded NUL.
        rows.push(Interface {
            name: "old\0row".into(),
            ..sample()
        });
        let storage = (rows.as_ptr(), rows.capacity());
        netdev::interfaces_into(&mut rows);
        assert!(rows.iter().all(|row| row.name != "old\0row"));
        if rows.len() <= storage.1 {
            assert_eq!((rows.as_ptr(), rows.capacity()), storage);
        }
    }
}

#[cfg(feature = "gateway")]
mod gateway {
    use super::*;
    use netdev::DefaultRouteError;

    const _: fn() -> Result<Interface, DefaultRouteError> = netdev::default_interface;
    const _: fn() -> Result<Interface, netdev::route::DefaultRouteError> =
        netdev::interface::default_interface;
    const _: fn() -> Result<NetworkDevice, DefaultRouteError> = netdev::default_gateway;
    const _: fn() -> Result<NetworkDevice, DefaultRouteError> = netdev::route::default_gateway;
    const _: fn() -> Option<IpAddr> = netdev::net::ip::local_ip_addr;

    #[test]
    fn route_errors_can_cross_thread_boundaries() {
        fn check<T: std::error::Error + Send + Sync + 'static>() {}
        check::<DefaultRouteError>();
    }
}

#[cfg(feature = "gateway")]
#[allow(deprecated)]
mod legacy_gateway {
    use super::*;

    const _: fn() -> Result<Interface, String> = netdev::get_default_interface;
    const _: fn() -> Result<Interface, String> = netdev::interface::get_default_interface;
    const _: fn() -> Result<Interface, String> = get_default_interface;
    const _: fn() -> Result<Interface, String> = Interface::default;
    const _: fn() -> Result<NetworkDevice, String> = netdev::get_default_gateway;
    const _: fn() -> Result<netdev::NetworkDevice, String> = netdev::route::get_default_gateway;
    const _: fn() -> Result<netdev::net::device::NetworkDevice, String> = get_default_gateway;
    const _: fn() -> Option<IpAddr> = netdev::net::ip::get_local_ipaddr;
}

#[test]
fn snapshot_types_keep_their_traits() {
    fn record<T: Clone + std::fmt::Debug + Eq + std::hash::Hash + Send + Sync + 'static>() {}
    fn copy<T: Copy>() {}

    record::<Interface>();
    record::<NetworkDevice>();
    record::<InterfaceStats>();
    record::<InterfaceType>();
    record::<OperState>();
    record::<Ipv6AddrFlags>();
    copy::<InterfaceType>();
    copy::<OperState>();
    copy::<Ipv6AddrFlags>();
}

// Deliberately spell out every field. A new field would break downstream literals.
fn sample() -> Interface {
    let mac: mac_addr::MacAddr = MacAddr::from_octets([2, 0, 0, 0, 0, 171]);
    let ipv4: ipnet::Ipv4Net = "192.0.2.9/24".parse::<Ipv4Net>().unwrap();
    let link_local: netdev::ipnet::Ipv6Net = "fe80::9/64".parse::<Ipv6Net>().unwrap();
    Interface {
        index: 7,
        name: "test0".into(),
        friendly_name: Some("Example".into()),
        description: None,
        if_type: InterfaceType::UnknownWithValue(123456),
        mac_addr: Some(mac),
        ipv4: vec![ipv4],
        ipv6: vec![link_local, "2001:db8::9/64".parse().unwrap()],
        ipv6_scope_ids: vec![7, 0],
        ipv6_addr_flags: vec![
            Ipv6AddrFlags {
                deprecated: false,
                temporary: true,
                tentative: false,
                duplicated: false,
                permanent: false,
            },
            Ipv6AddrFlags::default(),
        ],
        flags: 0,
        oper_state: OperState::LowerLayerDown,
        transmit_speed: Some(1_000_000_000),
        receive_speed: None,
        auto_negotiate: Some(false),
        dhcp_v4_enabled: Some(true),
        dhcp_v6_enabled: None,
        stats: Some(InterfaceStats {
            rx_bytes: 1 << 33,
            tx_bytes: 0,
            timestamp: Some(SystemTime::UNIX_EPOCH + Duration::new(42, 100)),
        }),
        #[cfg(feature = "gateway")]
        gateway: Some(NetworkDevice {
            mac_addr: MacAddr::zero(),
            ipv4: vec!["192.0.2.1".parse().unwrap()],
            ipv6: vec!["fe80::1".parse().unwrap()],
        }),
        #[cfg(feature = "gateway")]
        dns_servers: vec!["2001:db8::53".parse().unwrap()],
        mtu: Some(1500),
        #[cfg(feature = "gateway")]
        default: true,
    }
}

#[test]
fn snapshots_support_update_syntax_and_borrowed_access() {
    let rows = [
        Interface::dummy(),
        Interface {
            index: 8,
            ..sample()
        },
    ];
    let row = rows.iter().find(|row| row.index == 8).unwrap();
    let _: &netdev::net::mac::MacAddr = row.mac_addr.as_ref().unwrap();
    let _: &netdev::stats::counters::InterfaceStats = row.stats.as_ref().unwrap();
    let networks: Vec<ipnet::IpNet> = row.ip_addrs_with_prefix();
    assert_eq!(
        networks,
        [
            IpNet::V4(row.ipv4[0]),
            IpNet::V6(row.ipv6[0]),
            IpNet::V6(row.ipv6[1])
        ]
    );
    assert_eq!(rows[0].oper_state(), OperState::Unknown);
}

#[cfg(not(all(target_os = "android", feature = "android-jni")))]
#[test]
fn update_clears_unavailable_statistics() {
    let mut row = Interface {
        index: 0,
        name: "netdev-nonexistent-interface".into(),
        ..sample()
    };
    let mut expected = row.clone();
    expected.stats = None;
    row.update_stats().unwrap();
    assert_eq!(row, expected);
}

#[cfg(any(target_os = "linux", target_os = "android"))]
#[test]
fn invalid_interface_names_clear_cached_statistics() {
    for name in ["lo/", "./lo", "lo\0"] {
        let mut row = sample();
        row.name = name.into();
        row.update_stats().unwrap();
        assert!(row.stats.is_none(), "{name:?}");
    }
}

#[test]
fn interface_types_remain_exhaustive_and_preserve_unknown_codes() {
    use netdev::interface::types::InterfaceType::*;

    let kind: InterfaceType = InterfaceType::try_from(123456).unwrap();
    match kind {
        UnknownWithValue(code) => assert_eq!(code, 123456),
        Unknown
        | Ethernet
        | TokenRing
        | Fddi
        | BasicIsdn
        | PrimaryIsdn
        | Ppp
        | Loopback
        | Ethernet3Megabit
        | Slip
        | Atm
        | GenericModem
        | ProprietaryVirtual
        | FastEthernetT
        | Isdn
        | FastEthernetFx
        | Wireless80211
        | AsymmetricDsl
        | RateAdaptDsl
        | SymmetricDsl
        | VeryHighSpeedDsl
        | IPOverAtm
        | GigabitEthernet
        | Tunnel
        | MultiRateSymmetricDsl
        | HighPerformanceSerialBus
        | Wman
        | Wwan
        | Wwanpp
        | Wwanpp2
        | Bridge
        | Can
        | PeerToPeerWireless => panic!("unexpected classification: {kind:?}"),
    }
    assert_eq!(kind.value(), 123456);
}

#[cfg(target_os = "windows")]
#[test]
fn windows_unmapped_interface_types_decode_as_unknown() {
    use netdev::interface::types::InterfaceType::*;

    for kind in [Bridge, Can, PeerToPeerWireless, Wwan] {
        assert_eq!(kind.value(), u32::MAX, "{kind:?}");
    }
    assert_eq!(InterfaceType::try_from(u32::MAX), Ok(Unknown));
    assert_eq!(Unknown.value(), 1);
    assert_eq!(InterfaceType::try_from(1), Ok(Unknown));

    let code = u32::MAX - 1;
    assert_eq!(InterfaceType::try_from(code), Ok(UnknownWithValue(code)));
}

#[cfg(any(
    target_vendor = "apple",
    target_os = "freebsd",
    target_os = "netbsd",
    target_os = "openbsd",
    target_os = "illumos"
))]
mod if_type_codes {
    use super::InterfaceType;
    use InterfaceType::*;

    #[test]
    fn maps_known_codes_in_both_directions() {
        for (code, kind) in [
            (20, BasicIsdn),
            (21, PrimaryIsdn),
            (63, Isdn),
            (94, AsymmetricDsl),
            (95, RateAdaptDsl),
            (96, SymmetricDsl),
            #[cfg(any(target_os = "freebsd", target_os = "netbsd", target_os = "openbsd"))]
            (97, VeryHighSpeedDsl),
            (114, IPOverAtm),
            #[cfg(not(target_os = "illumos"))]
            (209, Bridge),
        ] {
            assert_eq!(InterfaceType::try_from(code), Ok(kind), "ifType {code}");
            assert_eq!(kind.value(), code, "{kind:?}");
        }
    }

    #[test]
    fn preserves_unrecognized_codes() {
        for code in [49, 149, 150, 151] {
            assert_eq!(InterfaceType::try_from(code), Ok(UnknownWithValue(code)));
            assert_eq!(UnknownWithValue(code).value(), code);
        }
    }

    #[test]
    fn unmapped_types_keep_the_sentinel() {
        assert_eq!(Unknown.value(), u32::MAX);
        assert_eq!(PeerToPeerWireless.value(), u32::MAX);
        assert_eq!(InterfaceType::try_from(u32::MAX), Ok(Unknown));

        #[cfg(any(target_vendor = "apple", target_os = "illumos"))]
        {
            assert_eq!(VeryHighSpeedDsl.value(), u32::MAX);
            assert_eq!(InterfaceType::try_from(97), Ok(UnknownWithValue(97)));
        }
        #[cfg(target_os = "illumos")]
        {
            assert_eq!(Bridge.value(), u32::MAX);
            assert_eq!(InterfaceType::try_from(209), Ok(UnknownWithValue(209)));
        }
    }
}

#[test]
fn operational_states_remain_exhaustive_and_round_trip() {
    use netdev::interface::state::OperState::*;

    for state in [
        Unknown,
        NotPresent,
        Down,
        LowerLayerDown,
        Testing,
        Dormant,
        Up,
    ] {
        let name = match state {
            Unknown => "unknown",
            NotPresent => "notpresent",
            Down => "down",
            LowerLayerDown => "lowerlayerdown",
            Testing => "testing",
            Dormant => "dormant",
            Up => "up",
        };
        assert_eq!(state.as_str(), name);
        assert_eq!(state.to_string(), name);
        assert_eq!(name.parse::<OperState>(), Ok(state));
    }
    assert_eq!("invalid".parse::<OperState>(), Err(()));
}

#[cfg(feature = "serde")]
#[test]
fn snapshots_read_and_write_the_0_48_json_shape() {
    use serde_json::Value;

    let expected = vec![Interface::dummy(), sample()];
    let json: Value = serde_json::from_str(include_str!("fixtures/interfaces.json")).unwrap();
    #[cfg(not(feature = "gateway"))]
    let json = {
        let mut json = json;
        for row in json.as_array_mut().unwrap() {
            for key in ["gateway", "dns_servers", "default"] {
                row.as_object_mut().unwrap().remove(key).unwrap();
            }
        }
        json
    };
    assert_eq!(serde_json::to_value(&expected).unwrap(), json);
    assert_eq!(
        serde_json::from_value::<Vec<Interface>>(json).unwrap(),
        expected
    );
}

#[cfg(feature = "serde")]
#[test]
fn deserialized_addresses_survive_incomplete_ipv6_metadata() {
    let mut row = sample();
    let networks = row.ip_addrs_with_prefix();
    // A caller can persist a row after editing each vector independently.
    row.ipv6_scope_ids.truncate(1);
    row.ipv6_addr_flags.clear();
    let json = serde_json::to_vec(&row).unwrap();
    let restored: Interface = serde_json::from_slice(&json).unwrap();
    assert_eq!(restored, row);
    assert_eq!(restored.ip_addrs_with_prefix(), networks);
}

// These types and import paths are part of the target-specific public API.
mod flags {
    use netdev::Interface;
    use netdev::interface::flags;

    #[cfg(unix)]
    use libc::c_int as Flag;
    #[cfg(windows)]
    use std::primitive::u32 as Flag;

    const _: Flag = flags::IFF_UP;
    const _: Flag = flags::IFF_BROADCAST;
    const _: Flag = flags::IFF_LOOPBACK;
    const _: Flag = flags::IFF_POINTOPOINT;
    const _: Flag = flags::IFF_MULTICAST;
    const _: fn(&Interface) -> bool = flags::is_running;
    const _: fn(&Interface) -> bool = flags::is_physical_interface;

    #[cfg(unix)]
    const _: Flag = flags::IFF_RUNNING;
    #[cfg(target_os = "linux")]
    const _: Flag = flags::IFF_LOWER_UP;
    #[cfg(windows)]
    const _: fn(u32) -> bool = flags::is_connector_present;
    #[cfg(any(
        target_vendor = "apple",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd"
    ))]
    const _: fn(&str) -> std::io::Result<u32> = flags::get_interface_flags;
}
