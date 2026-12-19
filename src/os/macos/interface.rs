use crate::os::darwin::types::{get_functional_type, interface_type_by_name};
use crate::os::macos::sc::{get_sc_interface_map, is_fd_exhausted, read_sc_plist_interface_map};
#[cfg(feature = "macos-wifi-tx-rate")]
use crate::os::macos::wifi::get_wifi_transmit_rate;
#[cfg(feature = "gateway")]
use crate::os::unix::route::{attach_gateways, mark_default};
use crate::{
    interface::interface::Interface,
    os::{macos::sc::SCInterface, unix::interface::unix_interfaces},
    prelude::InterfaceType,
};

use std::collections::HashMap;

pub fn interfaces() -> Vec<Interface> {
    let mut ifaces: Vec<Interface> = unix_interfaces();

    let if_extra_map: HashMap<String, SCInterface> = match read_sc_plist_interface_map() {
        Ok(map) => map,
        // With no free file descriptors, SystemConfiguration cannot map its
        // preferences and SCNetworkInterfaceGetLocalizedDisplayName crashes
        // inside CoreFoundation. Return the interfaces without SC metadata.
        Err(err) if is_fd_exhausted(&err) => HashMap::new(),
        // Fallback to SCNetworkInterfaceCopyAll ...
        Err(_) => get_sc_interface_map(),
    };

    #[cfg(feature = "gateway")]
    let gateway_map = crate::os::darwin::route::get_gateway_map();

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

        if let Some(sc_inface) = if_extra_map.get(&iface.name) {
            if let Some(sc_type) = sc_inface.if_type() {
                if iface.if_type.should_replace_with(sc_type) {
                    iface.if_type = sc_type;
                }
            }
            iface.friendly_name = sc_inface.friendly_name.clone();
            iface.dhcp_v4_enabled = sc_inface.dhcp_v4_enabled;
            iface.dhcp_v6_enabled = sc_inface.dhcp_v6_enabled;
        }

        #[cfg(feature = "macos-wifi-tx-rate")]
        if iface.if_type == InterfaceType::Wireless80211 && iface.is_up() {
            iface.transmit_speed = get_wifi_transmit_rate(&iface.name).or(iface.transmit_speed);
        }
    }

    #[cfg(feature = "gateway")]
    {
        attach_gateways(&mut ifaces, gateway_map, std::convert::identity);
        mark_default(
            &mut ifaces,
            crate::net::ip::get_local_ipaddr(),
            None,
            crate::os::unix::dns::get_system_dns_conf,
        );
    }

    ifaces
}
