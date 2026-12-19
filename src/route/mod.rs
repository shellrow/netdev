use crate::interface::interface::Interface;
use crate::net::device::NetworkDevice;

/// Returns the default gateway associated with the active default interface.
///
/// Uses the same interface selection as [`crate::get_default_interface`]. Returns an error
/// when no default interface can be determined or its gateway information is unavailable.
pub fn get_default_gateway() -> Result<NetworkDevice, String> {
    resolve_default_gateway(crate::interface::collect_snapshot())
}

fn resolve_default_gateway(interfaces: Vec<Interface>) -> Result<NetworkDevice, String> {
    crate::interface::resolve_default_interface(interfaces)?
        .gateway
        .ok_or_else(|| String::from("Default Gateway not found"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(all(unix, not(target_os = "illumos")))]
    #[test]
    fn split_tunnel_keeps_the_route_selected_sources_gateway() {
        use crate::os::unix::route::{attach_gateways, mark_default};
        use std::collections::HashMap;

        let mut tunnel = Interface::dummy();
        tunnel.index = 7;
        tunnel.if_type = crate::interface::types::InterfaceType::Tunnel;
        tunnel.ipv4.push("10.0.0.1/8".parse().unwrap());
        let mut uplink = Interface::dummy();
        uplink.index = 9;
        uplink.ipv4.push("192.0.2.2/24".parse().unwrap());
        let mut rows = vec![tunnel, uplink];
        let mut gateway = NetworkDevice::new();
        gateway.ipv4.push("192.0.2.1".parse().unwrap());
        attach_gateways(
            &mut rows,
            HashMap::from([(7, NetworkDevice::new()), (9, gateway.clone())]),
            std::convert::identity,
        );
        // A fixed probe in 10/8 would use the tunnel. The route-aware probe used the uplink.
        mark_default(
            &mut rows,
            Some("192.0.2.2".parse().unwrap()),
            None,
            Vec::new,
        );
        assert_eq!(resolve_default_gateway(rows), Ok(gateway));
    }

    #[test]
    fn uses_platform_default_without_requiring_a_local_ip() {
        let mut default = Interface::dummy();
        default.index = 2;
        default.default = true;
        let mut gateway = NetworkDevice::new();
        gateway.ipv4.push("192.0.2.1".parse().unwrap());
        default.gateway = Some(gateway.clone());
        assert_eq!(
            resolve_default_gateway(vec![Interface::dummy(), default]),
            Ok(gateway)
        );
    }

    #[test]
    fn does_not_use_another_interfaces_gateway() {
        let mut other = Interface::dummy();
        other.index = 2;
        other.gateway = Some(NetworkDevice::new());
        let mut default = Interface::dummy();
        default.index = 2;
        default.default = true;
        assert_eq!(
            resolve_default_gateway(vec![other, default]),
            Err("Default Gateway not found".into())
        );
    }
}
