use crate::interface::interface::Interface;
use crate::net::device::NetworkDevice;
use std::fmt;

/// Why a [default interface](crate::default_interface) or [gateway](default_gateway)
/// lookup failed.
///
/// Match the variant to handle a specific outcome. The underlying cause
/// may be unknown even when the lookup fails.
#[derive(Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum DefaultRouteError {
    /// The platform did not select an interface and no fallback source was available.
    SelectionUnavailable,
    /// The fallback source address did not match any interface in the snapshot.
    NoMatchingInterface,
    /// The selected interface had no gateway information.
    GatewayUnavailable,
}

impl fmt::Display for DefaultRouteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::SelectionUnavailable => "could not determine the default interface",
            Self::NoMatchingInterface => "no interface matches the selected source address",
            Self::GatewayUnavailable => {
                "gateway information is unavailable for the default interface"
            }
        })
    }
}

impl std::error::Error for DefaultRouteError {}

impl DefaultRouteError {
    // Keep the exact 0.x messages independent of the human-readable Display text.
    pub(crate) fn into_legacy_message(self) -> String {
        match self {
            Self::SelectionUnavailable => "Local IP address not found",
            Self::NoMatchingInterface => "Default interface not found",
            Self::GatewayUnavailable => "Default Gateway not found",
        }
        .into()
    }
}

/// Returns the gateway associated with the [default interface](crate::default_interface).
///
/// A known gateway can have a zero MAC address if address resolution failed.
///
/// # Errors
///
/// Propagates interface selection errors and returns [`DefaultRouteError::GatewayUnavailable`]
/// if the selected interface has no gateway information.
///
/// # Examples
///
/// ```no_run
/// use netdev::DefaultRouteError;
///
/// # fn main() -> Result<(), DefaultRouteError> {
/// match netdev::default_gateway() {
///     Ok(gateway) => println!("{gateway:?}"),
///     Err(DefaultRouteError::GatewayUnavailable) => println!("No gateway information"),
///     Err(error) => return Err(error),
/// }
/// # Ok(())
/// # }
/// ```
pub fn default_gateway() -> Result<NetworkDevice, DefaultRouteError> {
    resolve_default_gateway(crate::interface::collect_snapshot())
}

/// Returns the [default gateway](default_gateway) with the original string errors.
#[deprecated(
    since = "1.0.0",
    note = "Use `netdev::default_gateway()`, which returns `DefaultRouteError` on failure."
)]
pub fn get_default_gateway() -> Result<NetworkDevice, String> {
    default_gateway().map_err(DefaultRouteError::into_legacy_message)
}

fn resolve_default_gateway(interfaces: Vec<Interface>) -> Result<NetworkDevice, DefaultRouteError> {
    crate::interface::resolve_default_interface(interfaces)?
        .gateway
        .ok_or(DefaultRouteError::GatewayUnavailable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_messages_preserve_the_original_spelling() {
        use DefaultRouteError::*;
        for (error, message) in [
            (SelectionUnavailable, "Local IP address not found"),
            (NoMatchingInterface, "Default interface not found"),
            (GatewayUnavailable, "Default Gateway not found"),
        ] {
            assert_eq!(error.into_legacy_message(), message);
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn an_unmarked_linux_snapshot_propagates_selection_failure() {
        assert_eq!(
            resolve_default_gateway(vec![Interface::dummy()]),
            Err(DefaultRouteError::SelectionUnavailable)
        );
    }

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
            Err(DefaultRouteError::GatewayUnavailable)
        );
    }
}
