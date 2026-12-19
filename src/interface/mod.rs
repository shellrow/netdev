pub mod flags;
pub mod interface;
pub mod ipv6_addr_flags;
pub mod mtu;
pub mod state;
pub mod types;

use crate::interface::interface::Interface;

#[cfg(feature = "gateway")]
use crate::route::DefaultRouteError;
#[cfg(feature = "gateway")]
use std::net::IpAddr;

/// Returns the default interface from a fresh snapshot.
///
/// The first interface marked as default wins. Linux considers more-specific
/// routes during discovery. On other platforms, if no interface is marked,
/// the lookup tries to match the [source address](crate::net::ip::local_ip_addr)
/// and leaves the selected interface's `default` flag unchanged.
/// A selected interface may have no gateway.
///
/// # Errors
///
/// Returns [`DefaultRouteError::SelectionUnavailable`] if selection failed without
/// a fallback source, or [`DefaultRouteError::NoMatchingInterface`] if the fallback
/// source did not match any interface.
///
/// # Examples
///
/// Callers returning `Result<_, String>` can format the error for display.
/// The resulting text may differ from the original 0.x messages.
///
/// ```no_run
/// # fn main() -> Result<(), String> {
/// let interface = netdev::default_interface().map_err(|err| err.to_string())?;
/// println!("{}", interface.name);
/// # Ok(())
/// # }
/// ```
#[cfg(feature = "gateway")]
pub fn default_interface() -> Result<Interface, DefaultRouteError> {
    resolve_default_interface(collect_snapshot())
}

/// Returns the [default interface](default_interface) with the original string errors.
#[cfg(feature = "gateway")]
#[deprecated(
    since = "1.0.0",
    note = "Use `netdev::default_interface()`, which returns `DefaultRouteError` on failure."
)]
pub fn get_default_interface() -> Result<Interface, String> {
    default_interface().map_err(DefaultRouteError::into_legacy_message)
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
pub(crate) fn resolve_default_interface(
    ifaces: Vec<Interface>,
) -> Result<Interface, DefaultRouteError> {
    resolve_with_source(ifaces, || {
        // Linux already performed the source lookup against its route snapshot.
        if cfg!(target_os = "linux") {
            None
        } else {
            crate::net::ip::local_ip_addr()
        }
    })
}

#[cfg(feature = "gateway")]
fn resolve_with_source(
    mut ifaces: Vec<Interface>,
    source: impl FnOnce() -> Option<IpAddr>,
) -> Result<Interface, DefaultRouteError> {
    if let Some(pos) = ifaces.iter().position(|iface| iface.default) {
        return Ok(ifaces.swap_remove(pos));
    }

    let local_ip = source().ok_or(DefaultRouteError::SelectionUnavailable)?;
    let pos = default_interface_position(&ifaces, local_ip)
        .ok_or(DefaultRouteError::NoMatchingInterface)?;
    Ok(ifaces.swap_remove(pos))
}

pub(crate) fn collect_snapshot() -> Vec<Interface> {
    let mut ifaces = Vec::new();
    fill_snapshot(&mut ifaces);
    ifaces
}

fn fill_snapshot(ifaces: &mut Vec<Interface>) {
    #[cfg(target_os = "android")]
    use crate::os::android::interface as backend;
    #[cfg(any(target_os = "freebsd", target_os = "openbsd", target_os = "netbsd"))]
    use crate::os::bsd::interface as backend;
    #[cfg(target_os = "illumos")]
    use crate::os::illumos::interface as backend;
    #[cfg(any(target_os = "ios", target_os = "tvos"))]
    use crate::os::ios::interface as backend;
    #[cfg(target_os = "linux")]
    use crate::os::linux::interface as backend;
    #[cfg(target_os = "macos")]
    use crate::os::macos::interface as backend;
    #[cfg(target_os = "windows")]
    use crate::os::windows::interface as backend;

    ifaces.clear();
    #[cfg(any(target_os = "linux", target_os = "android", target_os = "windows"))]
    {
        // These backends still return their own storage.
        *ifaces = backend::interfaces();
    }
    #[cfg(not(any(target_os = "linux", target_os = "android", target_os = "windows")))]
    backend::fill_interfaces(ifaces);
}

#[cfg(all(
    test,
    not(any(target_os = "linux", target_os = "android", target_os = "windows"))
))]
#[test]
fn filling_a_snapshot_replaces_old_rows_and_reuses_sufficient_capacity() {
    let mut rows = Vec::with_capacity(32);
    for _ in 0..2 {
        // A native interface name cannot contain an embedded NUL.
        rows.push(Interface {
            name: "old\0row".into(),
            ..Interface::dummy()
        });
        let storage = (rows.as_ptr(), rows.capacity());
        fill_snapshot(&mut rows);
        assert!(rows.iter().all(|row| row.name != "old\0row"));
        if rows.len() <= storage.1 {
            assert_eq!((rows.as_ptr(), rows.capacity()), storage);
        }
    }
}

#[cfg(all(test, feature = "gateway"))]
mod tests {
    use crate::interface::types::InterfaceType;
    use crate::interface::{default_interface_position, interface::Interface};
    use crate::route::DefaultRouteError;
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
            Err(DefaultRouteError::SelectionUnavailable)
        );
        assert_eq!(
            super::resolve_with_source(rows, || Some("192.0.2.1".parse().unwrap())),
            Err(DefaultRouteError::NoMatchingInterface)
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
            Err(DefaultRouteError::SelectionUnavailable)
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
