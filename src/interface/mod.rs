pub mod flags;
pub mod interface;
pub mod ipv6_addr_flags;
pub mod mtu;
pub mod state;
pub mod types;

use crate::interface::interface::Interface;

#[cfg(feature = "gateway")]
use std::net::IpAddr;

/// Returns the interface currently used for the system's default route.
///
/// This function is available when the `gateway` feature is enabled.
///
/// Selection can use the source address from [`crate::net::ip::get_local_ipaddr`].
/// Linux consults the route table to avoid destinations covered by more-specific routes.
/// With a fixed probe destination, a more-specific route can select a different interface.
/// Returns an error if the platform data and source address do not identify an interface.
#[cfg(feature = "gateway")]
pub fn get_default_interface() -> Result<Interface, String> {
    resolve_default_interface(collect_snapshot())
}

/// Returns a list of the network interfaces.
///
/// Each `Interface` contains the data that could be collected at discovery time.
pub fn get_interfaces() -> Vec<Interface> {
    collect_snapshot()
}

/// Return a position in this snapshot. Native indices can be zero or repeated.
/// Keep the first containing subnet unless an exact source address appears.
#[cfg(feature = "gateway")]
pub(crate) fn default_interface_position(ifaces: &[Interface], local_ip: IpAddr) -> Option<usize> {
    let mut subnet_candidate = None;
    for (pos, iface) in ifaces.iter().enumerate() {
        match local_ip {
            IpAddr::V4(ip) => {
                for net in &iface.ipv4 {
                    if net.addr() == ip {
                        return Some(pos);
                    }
                    if subnet_candidate.is_none() && net.contains(&ip) {
                        subnet_candidate = Some(pos);
                    }
                }
            }
            IpAddr::V6(ip) => {
                for net in &iface.ipv6 {
                    if net.addr() == ip {
                        return Some(pos);
                    }
                    if subnet_candidate.is_none() && net.contains(&ip) {
                        subnet_candidate = Some(pos);
                    }
                }
            }
        }
    }
    subnet_candidate
}

#[cfg(feature = "gateway")]
pub(crate) fn resolve_default_interface(ifaces: Vec<Interface>) -> Result<Interface, String> {
    resolve_with_source(ifaces, || {
        // Linux already performed the source lookup against its route snapshot.
        if cfg!(target_os = "linux") {
            None
        } else {
            crate::net::ip::get_local_ipaddr()
        }
    })
}

#[cfg(feature = "gateway")]
fn resolve_with_source(
    mut ifaces: Vec<Interface>,
    source: impl FnOnce() -> Option<IpAddr>,
) -> Result<Interface, String> {
    if let Some(pos) = ifaces.iter().position(|iface| iface.default) {
        return Ok(ifaces.swap_remove(pos));
    }

    let local_ip = source().ok_or_else(|| String::from("Local IP address not found"))?;
    let pos = default_interface_position(&ifaces, local_ip)
        .ok_or_else(|| String::from("Default interface not found"))?;
    Ok(ifaces.swap_remove(pos))
}

pub(crate) fn collect_snapshot() -> Vec<Interface> {
    #[cfg(target_os = "linux")]
    {
        crate::os::linux::interface::interfaces()
    }
    #[cfg(target_os = "android")]
    {
        crate::os::android::interface::interfaces()
    }
    #[cfg(target_os = "windows")]
    {
        crate::os::windows::interface::interfaces()
    }
    #[cfg(target_os = "macos")]
    {
        crate::os::macos::interface::interfaces()
    }
    #[cfg(any(target_os = "ios", target_os = "tvos"))]
    {
        crate::os::ios::interface::interfaces()
    }
    #[cfg(any(target_os = "freebsd", target_os = "openbsd", target_os = "netbsd"))]
    {
        crate::os::bsd::interface::interfaces()
    }
    #[cfg(target_os = "illumos")]
    {
        crate::os::illumos::interface::interfaces()
    }
}

#[cfg(all(test, feature = "gateway"))]
mod tests {
    use crate::interface::types::InterfaceType;
    use crate::interface::{default_interface_position, interface::Interface};
    use ipnet::{Ipv4Net, Ipv6Net};
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

    #[test]
    fn source_match_keeps_the_exact_row_when_indices_repeat() {
        for index in [0, 7] {
            let a = Interface {
                name: "a".into(),
                index,
                ipv4: vec!["192.0.2.10/24".parse().unwrap()],
                ipv6: vec!["2001:db8::10/64".parse().unwrap()],
                ..Interface::dummy()
            };
            let b = Interface {
                name: "b".into(),
                index,
                ipv4: vec!["192.0.2.11/24".parse().unwrap()],
                ipv6: vec!["2001:db8::11/64".parse().unwrap()],
                dns_servers: vec!["192.0.2.53".parse().unwrap()],
                gateway: Some(crate::NetworkDevice::new()),
                ..Interface::dummy()
            };
            for ip in ["192.0.2.11", "2001:db8::11"] {
                for rows in [vec![a.clone(), b.clone()], vec![b.clone(), a.clone()]] {
                    let selected =
                        super::resolve_with_source(rows, || Some(ip.parse().unwrap())).unwrap();
                    assert_eq!(selected.name, "b", "index={index}, source={ip}");
                    assert_eq!(selected, b);
                }
            }
        }
    }

    #[test]
    fn missing_and_unmatched_sources_have_distinct_errors() {
        let rows = vec![Interface {
            if_type: InterfaceType::Tunnel,
            ..Interface::dummy()
        }];
        assert_eq!(
            super::resolve_with_source(rows.clone(), || None),
            Err("Local IP address not found".into())
        );
        assert_eq!(
            super::resolve_with_source(rows, || Some("192.0.2.1".parse().unwrap())),
            Err("Default interface not found".into())
        );
    }

    #[test]
    fn later_exact_match_wins_otherwise_first_containing_subnet_wins() {
        let rows = [
            Interface {
                index: 7,
                ipv4: vec!["192.0.2.1/24".parse().unwrap()],
                ipv6: vec!["2001:db8::1/48".parse().unwrap()],
                ..Interface::dummy()
            },
            Interface {
                index: 9,
                ipv4: vec!["192.0.2.2/28".parse().unwrap()],
                ipv6: vec!["2001:db8::2/64".parse().unwrap()],
                ..Interface::dummy()
            },
        ];
        for (ip, pos) in [
            ("192.0.2.2", 1),
            ("2001:db8::2", 1),
            ("192.0.2.3", 0),
            ("2001:db8::3", 0),
        ] {
            assert_eq!(
                default_interface_position(&rows, ip.parse().unwrap()),
                Some(pos),
                "{ip}"
            );
        }
    }

    #[test]
    fn first_marked_interface_wins_even_without_gateway_metadata() {
        let marked = |index| Interface {
            index,
            default: true,
            ..Interface::dummy()
        };
        let rows = vec![Interface::dummy(), marked(7), marked(9)];
        assert_eq!(
            super::resolve_with_source(rows, || panic!("unexpected source lookup")),
            Ok(marked(7))
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn unmarked_linux_snapshot_preserves_the_lookup_error() {
        assert_eq!(
            super::resolve_default_interface(vec![Interface::dummy()]),
            Err("Local IP address not found".into())
        );
    }

    #[test]
    fn exact_match_and_fallback_v4() {
        let mut a = Interface::dummy();
        a.index = 1;
        a.if_type = InterfaceType::Ethernet;
        a.ipv4 = vec![Ipv4Net::new(Ipv4Addr::new(192, 168, 1, 10), 24).unwrap()];

        let mut b = Interface::dummy();
        b.index = 2;
        b.if_type = InterfaceType::Ethernet;
        b.ipv4 = vec![Ipv4Net::new(Ipv4Addr::new(10, 0, 0, 2), 8).unwrap()];

        // Prefers exact match
        let local = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 10));
        assert_eq!(
            default_interface_position(&[a.clone(), b.clone()], local),
            Some(0)
        );

        // Fallback to subnet match
        let in_subnet = IpAddr::V4(Ipv4Addr::new(10, 0, 5, 23));
        assert_eq!(default_interface_position(&[a, b], in_subnet), Some(1));
    }

    #[test]
    fn exact_match_and_fallback_v6() {
        let mut a = Interface::dummy();
        a.index = 11;
        a.if_type = InterfaceType::Ethernet;
        a.ipv6 = vec![Ipv6Net::new("2001:db8::10".parse::<Ipv6Addr>().unwrap(), 64).unwrap()];

        let mut b = Interface::dummy();
        b.index = 22;
        b.if_type = InterfaceType::Ethernet;
        b.ipv6 = vec![Ipv6Net::new("2606:4700::2".parse::<Ipv6Addr>().unwrap(), 32).unwrap()];

        // Prefers exact match
        let local = IpAddr::V6("2001:db8::10".parse().unwrap());
        assert_eq!(
            default_interface_position(&[a.clone(), b.clone()], local),
            Some(0)
        );

        // Fallback to subnet match
        let in_subnet = IpAddr::V6("2606:4700::abcd".parse().unwrap());
        assert_eq!(default_interface_position(&[a, b], in_subnet), Some(1));
    }

    #[test]
    fn no_exact_nor_subnet() {
        let mut a = Interface::dummy();
        a.index = 3;
        a.ipv4 = vec![Ipv4Net::new(Ipv4Addr::new(192, 168, 0, 5), 24).unwrap()];
        let local = IpAddr::V4(Ipv4Addr::new(172, 16, 0, 1));
        assert_eq!(default_interface_position(&[a], local), None);
    }
}
