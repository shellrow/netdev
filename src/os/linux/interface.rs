use super::dhcp::DhcpLookup;
use super::netlink;
use crate::interface::interface::Interface;
use crate::os::linux::netlink_data::fill_from_netlink;
#[cfg(feature = "gateway")]
use crate::os::unix::route::{attach_gateways, mark_default};

#[cfg(feature = "gateway")]
use crate::net::{device::NetworkDevice, mac::MacAddr};
#[cfg(feature = "gateway")]
use crate::os::unix::dns::get_system_dns_conf;
#[cfg(feature = "gateway")]
use std::collections::HashMap;

pub(crate) fn fill_interfaces(ifaces: &mut Vec<Interface>) {
    fill_from_netlink(ifaces, netlink::collect_interfaces());

    // Fill gateway info if feature enabled
    #[cfg(feature = "gateway")]
    let default_source = match netlink::collect_routes() {
        Ok(routes) => {
            attach_gateways(ifaces, routes.gateways, |row| NetworkDevice {
                mac_addr: row.mac.map(MacAddr::from_octets).unwrap_or(MacAddr::zero()),
                ipv4: row.gw_v4,
                ipv6: row.gw_v6,
            });
            routes.default_source
        }
        Err(_) => {
            // Fallback: procfs
            let mut gateway_map: HashMap<String, NetworkDevice> = super::procfs::get_gateway_map();
            for iface in ifaces.iter_mut() {
                if let Some(gateway) = gateway_map.remove(&iface.name) {
                    iface.gateway = Some(gateway);
                }
            }
            crate::net::ip::local_ip_addr()
        }
    };

    // Fill other info
    let mut dhcp_lookup = DhcpLookup::default();
    for iface in ifaces.iter_mut() {
        iface.if_type = super::sysfs::get_interface_type(&iface.name);
        let if_speed = super::sysfs::get_interface_speed(&iface.name);
        iface.transmit_speed = if_speed;
        iface.receive_speed = if_speed;
        let dhcp = dhcp_lookup.get(&iface.name, iface.index);
        iface.dhcp_v4_enabled = dhcp.v4;
        iface.dhcp_v6_enabled = dhcp.v6;
        iface.oper_state = super::sysfs::operstate(&iface.name);

        if iface.stats.is_none() {
            iface.stats = crate::stats::counters::get_stats_from_name(&iface.name);
        }

        if iface.mtu.is_none() {
            iface.mtu = super::mtu::get_mtu(&iface.name);
        }
    }
    #[cfg(feature = "gateway")]
    mark_default(ifaces, default_source, None, get_system_dns_conf);
}
