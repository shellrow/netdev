use crate::interface::types::InterfaceType;
#[cfg(feature = "gateway")]
use crate::net::device::NetworkDevice;
use crate::os::darwin::types::{get_functional_type, interface_type_by_name};
#[cfg(feature = "gateway")]
use crate::os::unix::route::{attach_gateways, mark_default, path_name_matches};
use crate::{interface::interface::Interface, os::unix::interface::unix_interfaces};
#[cfg(feature = "gateway")]
use std::net::IpAddr;

#[cfg(feature = "gateway")]
fn apply_default_path(
    ifaces: &mut [Interface],
    source: Option<IpAddr>,
    path: Option<&super::network::NWPathSnapshot>,
    system_dns: impl FnOnce() -> Vec<IpAddr>,
) {
    let path = path.filter(|snapshot| snapshot.satisfied);
    let mut links = path
        .into_iter()
        .flat_map(|snapshot| &snapshot.interfaces)
        .filter(|link| link.if_type != InterfaceType::Loopback);
    let first = links.next();
    let path_hint = first.map(|link| (link.index, link.bsd_name.as_str()));
    let Some(iface) = mark_default(ifaces, source, path_hint, system_dns) else {
        return;
    };

    // Network.framework lists gateways for the whole path, without per-link ownership.
    let (Some(path), Some(link)) = (path, first) else {
        return;
    };
    if links.next().is_some()
        || link.index == 0
        || link.index != iface.index
        || !path_name_matches(iface, &link.bsd_name)
    {
        return;
    }
    for gateway in &path.gateways {
        let Some(ip) = gateway.ip_for(iface.index) else {
            continue;
        };
        let device = iface.gateway.get_or_insert_with(NetworkDevice::new);
        match ip {
            IpAddr::V4(v4) if !device.ipv4.contains(&v4) => device.ipv4.push(v4),
            IpAddr::V6(v6) if !device.ipv6.contains(&v6) => device.ipv6.push(v6),
            _ => {}
        }
    }
}

pub(crate) fn fill_interfaces(ifaces: &mut Vec<Interface>) {
    unix_interfaces(ifaces);

    let nw_path_snapshot = super::network::current_path_snapshot();
    let nw_iface_map = nw_path_snapshot
        .as_ref()
        .map(|snapshot| snapshot.interface_map())
        .unwrap_or_default();

    #[cfg(feature = "gateway")]
    {
        attach_gateways(
            ifaces,
            crate::os::darwin::route::get_gateway_map(),
            std::convert::identity,
        );
        apply_default_path(
            ifaces,
            crate::net::ip::local_ip_addr(),
            nw_path_snapshot.as_ref(),
            super::dns::get_system_dns_conf,
        );
    }

    for iface in ifaces.iter_mut() {
        // If interface type is Ethernet, try to get a more accurate type
        if iface.if_type == InterfaceType::Ethernet {
            let ft: InterfaceType = get_functional_type(&iface.name);
            if ft != InterfaceType::Unknown {
                iface.if_type = ft;
            }
        }

        if let Some(name_type) = interface_type_by_name(&iface.name) {
            iface.if_type = name_type;
        }

        if let Some(nw_iface) = nw_iface_map.get(&iface.name) {
            if iface.if_type.should_replace_with(nw_iface.if_type) {
                iface.if_type = nw_iface.if_type;
            }
        }
    }
}

#[cfg(all(test, feature = "gateway"))]
mod tests {
    use super::*;
    use crate::MacAddr;
    use crate::os::ios::network::{NWInterface, NWPathSnapshot, PathGateway};

    fn gateway(ip: &str, scope_id: u32) -> PathGateway {
        PathGateway {
            ip: ip.parse().unwrap(),
            scope_id,
        }
    }

    fn expected_gateway() -> NetworkDevice {
        let mut device = NetworkDevice::new();
        device.ipv6.push("fe80::1".parse().unwrap());
        device
    }

    fn path() -> NWPathSnapshot {
        NWPathSnapshot {
            satisfied: true,
            interfaces: vec![NWInterface {
                index: 7,
                bsd_name: "en0".into(),
                if_type: InterfaceType::Ethernet,
            }],
            gateways: vec![gateway("fe80::1", 0)],
        }
    }

    fn source_row(index: u32, name: &str) -> Interface {
        let mut row = Interface::dummy();
        row.index = index;
        row.name = name.into();
        row.ipv4.push("192.0.2.2/24".parse().unwrap());
        row
    }

    #[test]
    fn source_tunnel_skips_an_unrelated_gateway() {
        let path = path();
        let mut rows = [Interface::dummy(), source_row(42, "utun0")];
        rows[0].index = 7;
        rows[0].name = "en0".into();
        let dns: IpAddr = "192.0.2.53".parse().unwrap();
        let source = "192.0.2.2".parse().unwrap();
        apply_default_path(&mut rows, Some(source), Some(&path), || vec![dns]);

        assert!(!rows[0].default && rows[0].gateway.is_none() && rows[0].dns_servers.is_empty());
        assert!(rows[1].default);
        assert_eq!(rows[1].dns_servers, [dns]);
        assert!(rows[1].gateway.is_none());
    }

    #[test]
    fn an_unidentified_or_reused_path_index_preserves_the_native_gateway() {
        let mut native = NetworkDevice::new();
        native.ipv4.push("192.0.2.1".parse().unwrap());
        for (path_index, index, name) in [
            (Some(7), 42, "utun0"),
            (Some(7), 7, "utun0"),
            (Some(0), 0, "en0"),
            (None, 7, "en0"),
        ] {
            let mut path = path();
            if let Some(path_index) = path_index {
                path.interfaces[0].index = path_index;
            } else {
                path.interfaces.clear();
            }
            let mut rows = [source_row(index, name)];
            rows[0].gateway = Some(native.clone());
            let source = "192.0.2.2".parse().unwrap();
            apply_default_path(&mut rows, Some(source), Some(&path), Vec::new);
            assert!(rows[0].default);
            assert_eq!(rows[0].gateway.as_ref(), Some(&native), "{name} / {index}");
        }
    }

    #[test]
    fn a_reused_path_index_cannot_select_an_unrelated_default() {
        let path = path();
        let mut row = source_row(7, "utun0");
        let mut native = NetworkDevice::new();
        native.ipv4.push("192.0.2.1".parse().unwrap());
        row.gateway = Some(native);

        for source in [None, Some("198.51.100.2".parse().unwrap())] {
            let mut rows = [row.clone()];
            apply_default_path(&mut rows, source, Some(&path), || {
                panic!("unexpected DNS lookup for {source:?}")
            });
            assert_eq!(rows[0], row);
        }
    }

    #[test]
    fn a_missing_name_keeps_the_unique_index_fallback() {
        for (path_name, row_name) in [("", "en0"), ("en0", "")] {
            let mut path = path();
            path.interfaces[0].bsd_name = path_name.into();
            let mut rows = [source_row(7, row_name)];
            let dns: IpAddr = "192.0.2.53".parse().unwrap();
            apply_default_path(&mut rows, None, Some(&path), || vec![dns]);
            assert!(rows[0].default);
            assert_eq!(rows[0].dns_servers, [dns]);
            assert_eq!(rows[0].gateway, Some(expected_gateway()));
        }
    }

    #[test]
    fn multiple_links_supply_a_fallback_index_but_no_per_link_gateways() {
        let mut path = path();
        path.interfaces.push(NWInterface {
            index: 42,
            bsd_name: "utun0".into(),
            if_type: InterfaceType::Tunnel,
        });
        for source in [None, Some("192.0.2.2".parse().unwrap())] {
            let mut rows = [Interface::dummy(), source_row(42, "utun0")];
            rows[0].index = 7;
            rows[0].name = "en0".into();
            apply_default_path(&mut rows, source, Some(&path), Vec::new);
            assert_eq!(rows[0].default, source.is_none());
            assert_eq!(rows[1].default, source.is_some());
            assert!(rows.iter().all(|row| row.gateway.is_none()));
        }
    }

    #[test]
    fn a_matching_path_supplements_the_native_gateway_once() {
        let mut path = path();
        path.interfaces.insert(
            0,
            NWInterface {
                index: 1,
                bsd_name: "lo0".into(),
                if_type: InterfaceType::Loopback,
            },
        );
        let mut native = NetworkDevice::new();
        native.mac_addr = MacAddr::from_octets([2, 0, 0, 0, 0, 1]);
        native.ipv4.push("192.0.2.1".parse().unwrap());
        path.gateways.push(gateway("192.0.2.1", 0));
        let mut rows = [source_row(7, "en0")];
        rows[0].gateway = Some(native.clone());
        let source = "192.0.2.2".parse().unwrap();
        apply_default_path(&mut rows, Some(source), Some(&path), Vec::new);
        native.ipv6.push("fe80::1".parse().unwrap());
        assert_eq!(rows[0].gateway.as_ref(), Some(&native));
    }

    #[test]
    fn scoped_and_native_ipv6_gateways_are_the_same_router() {
        let mut path = path();
        path.gateways = vec![gateway("fe80:7::1", 7)];
        let native = expected_gateway();
        let mut rows = [source_row(7, "en0")];
        rows[0].gateway = Some(native.clone());
        apply_default_path(&mut rows, None, Some(&path), Vec::new);
        assert_eq!(rows[0].gateway, Some(native));
    }

    #[test]
    fn a_gateway_scoped_to_another_link_is_ignored() {
        let mut path = path();
        path.gateways = vec![
            gateway("fe80:8::1", 0),
            gateway("fe80::1", 8),
            gateway("fe80:8::1", 7),
            gateway("fe80:7::1", 8),
        ];
        let mut rows = [source_row(7, "en0")];
        apply_default_path(&mut rows, None, Some(&path), Vec::new);
        assert!(rows[0].default);
        assert!(rows[0].gateway.is_none());
    }

    #[test]
    fn path_gateways_deduplicate_after_scope_validation() {
        let mut path = path();
        path.gateways = vec![
            gateway("fe80:8::2", 8),
            gateway("fe80:7::1", 0),
            gateway("fe80::1", 7),
            gateway("fe80::1", 0),
            gateway("fe80:7::2", 7),
            gateway("2001:db8::1", 0),
        ];
        let mut rows = [source_row(7, "en0")];
        apply_default_path(&mut rows, None, Some(&path), Vec::new);
        let expected = ["fe80::1", "fe80::2", "2001:db8::1"]
            .map(|ip| ip.parse::<std::net::Ipv6Addr>().unwrap());
        assert_eq!(rows[0].gateway.as_ref().unwrap().ipv6, expected);
    }

    #[test]
    fn ambiguous_path_requires_a_source_before_merging_gateways() {
        let path = path();
        let mut rows = [Interface::dummy(), Interface::dummy()];
        rows[0].index = 7;
        rows[1].index = 7;
        rows[1].ipv4.push("192.0.2.2/24".parse().unwrap());
        apply_default_path(&mut rows, None, Some(&path), || {
            panic!("unexpected DNS lookup")
        });
        assert!(rows.iter().all(|r| !r.default && r.gateway.is_none()));

        let source = "192.0.2.2".parse().unwrap();
        let dns: IpAddr = "192.0.2.53".parse().unwrap();
        apply_default_path(&mut rows, Some(source), Some(&path), || vec![dns]);
        assert!(!rows[0].default && rows[0].gateway.is_none() && rows[0].dns_servers.is_empty());
        assert!(rows[1].default);
        assert_eq!(rows[1].gateway, Some(expected_gateway()));
        assert_eq!(rows[1].dns_servers, [dns]);
    }

    #[test]
    fn only_satisfied_paths_supply_a_fallback_or_gateway() {
        let mut path = path();
        let mut rows = [Interface::dummy()];
        rows[0].index = 7;
        path.satisfied = false;
        apply_default_path(&mut rows, None, Some(&path), || {
            panic!("unexpected DNS lookup")
        });
        assert!(!rows[0].default && rows[0].gateway.is_none());
        let mut sourced = [source_row(7, "en0")];
        let source = "192.0.2.2".parse().unwrap();
        apply_default_path(&mut sourced, Some(source), Some(&path), Vec::new);
        assert!(sourced[0].default && sourced[0].gateway.is_none());

        path.satisfied = true;
        apply_default_path(&mut rows, None, Some(&path), Vec::new);
        assert!(rows[0].default);
        assert_eq!(rows[0].gateway, Some(expected_gateway()));
    }
}
