use crate::interface::default_interface_position;
use crate::{Interface, NetworkDevice};
use std::collections::HashMap;
use std::net::IpAddr;

fn unique_position(ifaces: &[Interface], index: u32) -> Option<usize> {
    if index == 0 {
        return None;
    }
    let mut matches = ifaces
        .iter()
        .enumerate()
        .filter(|(_, iface)| iface.index == index);
    let (pos, _) = matches.next()?;
    matches.next().is_none().then_some(pos)
}

/// A native route only identifies an interface if its index is nonzero and unique.
pub(crate) fn attach_gateways<T>(
    ifaces: &mut [Interface],
    gateways: HashMap<u32, T>,
    device: impl Fn(T) -> NetworkDevice,
) {
    if gateways.len() <= 1 {
        for (index, gateway) in gateways {
            if let Some(pos) = unique_position(ifaces, index) {
                ifaces[pos].gateway = Some(device(gateway));
            }
        }
        return;
    }

    // Avoid scanning the full snapshot for each route on multi-homed systems.
    let mut positions = HashMap::with_capacity(gateways.len());
    for (pos, iface) in ifaces.iter().enumerate() {
        if iface.index != 0 && gateways.contains_key(&iface.index) {
            positions
                .entry(iface.index)
                .and_modify(|entry| *entry = None)
                .or_insert(Some(pos));
        }
    }
    for (index, gateway) in gateways {
        if let Some(&Some(pos)) = positions.get(&index) {
            ifaces[pos].gateway = Some(device(gateway));
        }
    }
}

/// An index can be reused between snapshots. Compare names when both are known.
pub(crate) fn path_name_matches(iface: &Interface, name: &str) -> bool {
    name.is_empty() || iface.name.is_empty() || iface.name == name
}

/// Source selection takes precedence over a native path hint. Only query system
/// DNS when the selected row has no per-interface resolvers.
pub(crate) fn mark_default<'a>(
    ifaces: &'a mut [Interface],
    source: Option<IpAddr>,
    path_hint: Option<(u32, &str)>,
    system_dns: impl FnOnce() -> Vec<IpAddr>,
) -> Option<&'a mut Interface> {
    let pos = source
        .and_then(|ip| default_interface_position(ifaces, ip))
        .or_else(|| {
            let (index, name) = path_hint?;
            unique_position(ifaces, index).filter(|&pos| path_name_matches(&ifaces[pos], name))
        })?;
    let iface = &mut ifaces[pos];
    iface.default = true;
    if iface.dns_servers.is_empty() {
        iface.dns_servers = system_dns();
    }
    Some(iface)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(index: u32, name: &str) -> Interface {
        Interface {
            index,
            name: name.into(),
            ..Interface::dummy()
        }
    }

    fn gateway() -> NetworkDevice {
        let mut device = NetworkDevice::new();
        device.ipv4.push("192.0.2.1".parse().unwrap());
        device
    }

    #[test]
    fn only_unique_nonzero_indices_receive_native_gateways() {
        let rows = [row(0, "unknown"), row(7, "a"), row(7, "b"), row(8, "c")];
        for indices in [&[0][..], &[7], &[8], &[0, 7, 8, 9]] {
            let mut snapshot = rows.clone();
            let gateways = indices.iter().map(|&index| (index, gateway())).collect();
            attach_gateways(&mut snapshot, gateways, std::convert::identity);
            assert_eq!(snapshot[..3], rows[..3]);
            assert_eq!(snapshot[3].gateway, indices.contains(&8).then(gateway));
        }
    }

    #[test]
    fn default_and_dns_follow_the_source_even_with_ambiguous_indices() {
        let dns: IpAddr = "192.0.2.53".parse().unwrap();
        for index in [0, 7] {
            for source in ["192.0.2.11", "2001:db8::11"] {
                let mut rows = [row(index, "a"), row(index, "b"), row(8, "c")];
                rows[0].ipv4.push("192.0.2.10/24".parse().unwrap());
                rows[1].ipv4.push("192.0.2.11/24".parse().unwrap());
                rows[0].ipv6.push("2001:db8::10/64".parse().unwrap());
                rows[1].ipv6.push("2001:db8::11/64".parse().unwrap());
                let selected = mark_default(
                    &mut rows,
                    Some(source.parse().unwrap()),
                    Some((8, "c")),
                    || vec![dns],
                )
                .unwrap();
                assert_eq!(selected.name, "b");
                assert!(selected.default);
                assert_eq!(selected.dns_servers, [dns]);
                for other in [&rows[0], &rows[2]] {
                    assert!(!other.default);
                    assert!(other.dns_servers.is_empty());
                }
                assert_eq!(
                    crate::interface::resolve_default_interface(rows.to_vec()).unwrap(),
                    rows[1]
                );
            }
        }
    }

    #[test]
    fn path_fallback_requires_one_known_interface() {
        let mut rows = [row(0, "unknown"), row(7, "a"), row(7, "b"), row(8, "c")];
        for hint in [
            None,
            Some((0, "unknown")),
            Some((7, "a")),
            Some((99, "c")),
            Some((8, "other")),
        ] {
            assert!(
                mark_default(&mut rows, None, hint, || panic!("unexpected DNS lookup")).is_none()
            );
        }
        assert!(rows.iter().all(|iface| !iface.default));
        let unmatched = "192.0.2.9".parse().unwrap();
        let dns: IpAddr = "192.0.2.53".parse().unwrap();
        let selected =
            mark_default(&mut rows, Some(unmatched), Some((8, "c")), || vec![dns]).unwrap();
        assert_eq!(selected.name, "c");
        assert!(selected.default);
        assert_eq!(selected.dns_servers, [dns]);
    }

    #[test]
    fn per_interface_dns_takes_precedence_over_system_dns() {
        let mut rows = [row(1, "a")];
        let dns: IpAddr = "2001:db8::53".parse().unwrap();
        rows[0].dns_servers.push(dns);
        rows[0].ipv4.push("192.0.2.1/24".parse().unwrap());
        mark_default(&mut rows, Some("192.0.2.1".parse().unwrap()), None, || {
            panic!("unexpected DNS lookup")
        });
        assert!(rows[0].default);
        assert_eq!(rows[0].dns_servers, [dns]);
    }
}
