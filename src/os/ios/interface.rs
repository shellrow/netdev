use crate::interface::types::InterfaceType;
use crate::os::darwin::types::{get_functional_type, interface_type_by_name};
#[cfg(feature = "gateway")]
use crate::os::unix::route::{attach_gateways, mark_default};
use crate::{interface::interface::Interface, os::unix::interface::unix_interfaces};
#[cfg(feature = "gateway")]
use crate::{net::device::NetworkDevice, net::mac::MacAddr};
#[cfg(feature = "gateway")]
use std::net::IpAddr;

#[cfg(feature = "gateway")]
fn merge_gateway(base: &mut NetworkDevice, supplement: &NetworkDevice) {
    if base.mac_addr == MacAddr::zero() && supplement.mac_addr != MacAddr::zero() {
        base.mac_addr = supplement.mac_addr;
    }

    for ip in &supplement.ipv4 {
        if !base.ipv4.contains(ip) {
            base.ipv4.push(*ip);
        }
    }

    for ip in &supplement.ipv6 {
        if !base.ipv6.contains(ip) {
            base.ipv6.push(*ip);
        }
    }
}

#[cfg(feature = "gateway")]
fn apply_default_path(
    ifaces: &mut [Interface],
    source: Option<IpAddr>,
    path: Option<&super::network::NWPathSnapshot>,
    system_dns: impl FnOnce() -> Vec<IpAddr>,
) {
    let path = path.filter(|snapshot| snapshot.satisfied);
    let path_index = path.and_then(|snapshot| snapshot.first_non_loopback_interface_index());
    let Some(iface) = mark_default(ifaces, source, path_index, system_dns) else {
        return;
    };
    if let Some(gateways) = path.and_then(|snapshot| snapshot.gateways.as_ref()) {
        merge_gateway(
            iface.gateway.get_or_insert_with(NetworkDevice::new),
            gateways,
        );
    }
}

pub fn interfaces() -> Vec<Interface> {
    let mut ifaces: Vec<Interface> = unix_interfaces();

    let nw_path_snapshot = super::network::current_path_snapshot();
    let nw_iface_map = nw_path_snapshot
        .as_ref()
        .map(|snapshot| snapshot.interface_map())
        .unwrap_or_default();

    #[cfg(feature = "gateway")]
    {
        attach_gateways(
            &mut ifaces,
            crate::os::darwin::route::get_gateway_map(),
            std::convert::identity,
        );
        apply_default_path(
            &mut ifaces,
            crate::net::ip::get_local_ipaddr(),
            nw_path_snapshot.as_ref(),
            super::dns::get_system_dns_conf,
        );
    }

    for iface in &mut ifaces {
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

    ifaces
}

#[cfg(all(test, feature = "gateway"))]
mod tests {
    use super::*;
    use crate::os::ios::network::{NWInterface, NWPathSnapshot};

    fn path() -> NWPathSnapshot {
        let mut gateway = NetworkDevice::new();
        gateway.ipv6.push("fe80::1".parse().unwrap());
        NWPathSnapshot {
            satisfied: true,
            interfaces: vec![NWInterface {
                index: 7,
                bsd_name: "en0".into(),
                if_type: InterfaceType::Ethernet,
            }],
            gateways: Some(gateway),
        }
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
        assert_eq!(rows[1].gateway, path.gateways);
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
        path.satisfied = true;
        apply_default_path(&mut rows, None, Some(&path), Vec::new);
        assert!(rows[0].default);
        assert_eq!(rows[0].gateway, path.gateways);
    }
}
