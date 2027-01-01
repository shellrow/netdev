use super::netlink;
use crate::interface::interface::Interface;
use crate::interface::types::InterfaceType;
use crate::os::linux::netlink_data::fill_from_netlink;
#[cfg(feature = "gateway")]
use crate::os::unix::route::{attach_gateways, mark_default};

#[cfg(feature = "gateway")]
use crate::net::{device::NetworkDevice, mac::MacAddr};
#[cfg(feature = "gateway")]
use crate::os::unix::dns::get_system_dns_conf;

fn type_is_ambiguous(if_type: InterfaceType) -> bool {
    matches!(
        if_type,
        InterfaceType::Unknown | InterfaceType::UnknownWithValue(_) | InterfaceType::Ethernet
    )
}

#[cfg(feature = "android-jni")]
fn finalize_interface(iface: &mut Interface, extras: Option<&super::api::InterfaceExtras>) {
    if let Some(sysfs_type) = super::sysfs::get_interface_type(&iface.name) {
        if iface.if_type.should_replace_with(sysfs_type) {
            iface.if_type = sysfs_type;
        }
    }

    if type_is_ambiguous(iface.if_type)
        && let Some(guessed_type) = super::types::guess_type_by_name(&iface.name)
    {
        iface.if_type = guessed_type;
    }

    if let Some(extra) = extras {
        if iface.transmit_speed.is_none() {
            iface.transmit_speed = extra.transmit_speed;
        }
        if iface.receive_speed.is_none() {
            iface.receive_speed = extra.receive_speed;
        }
        if iface.auto_negotiate.is_none() {
            iface.auto_negotiate = extra.auto_negotiate;
        }
        if iface.stats.is_none() {
            iface.stats = extra.stats.clone();
        }
        if iface.dhcp_v4_enabled.is_none() {
            iface.dhcp_v4_enabled = extra.dhcp_v4_enabled;
        }
        if iface.dhcp_v6_enabled.is_none() {
            iface.dhcp_v6_enabled = extra.dhcp_v6_enabled;
        }
        #[cfg(feature = "gateway")]
        if iface.dns_servers.is_empty() {
            iface.dns_servers = extra.dns_servers.clone();
        }
    }

    if iface.transmit_speed.is_none() || iface.receive_speed.is_none() {
        let speed = super::sysfs::get_interface_speed(&iface.name);
        if iface.transmit_speed.is_none() {
            iface.transmit_speed = speed;
        }
        if iface.receive_speed.is_none() {
            iface.receive_speed = speed;
        }
    }

    if iface.stats.is_none() {
        iface.stats = crate::stats::counters::get_stats_from_name(&iface.name);
    }

    if iface.mtu.is_none() {
        iface.mtu = crate::os::linux::mtu::get_mtu(&iface.name);
    }
}

#[cfg(not(feature = "android-jni"))]
fn finalize_interface(iface: &mut Interface) {
    if let Some(sysfs_type) = super::sysfs::get_interface_type(&iface.name) {
        if iface.if_type.should_replace_with(sysfs_type) {
            iface.if_type = sysfs_type;
        }
    }

    if type_is_ambiguous(iface.if_type)
        && let Some(guessed_type) = super::types::guess_type_by_name(&iface.name)
    {
        iface.if_type = guessed_type;
    }

    if iface.transmit_speed.is_none() || iface.receive_speed.is_none() {
        let speed = super::sysfs::get_interface_speed(&iface.name);
        if iface.transmit_speed.is_none() {
            iface.transmit_speed = speed;
        }
        if iface.receive_speed.is_none() {
            iface.receive_speed = speed;
        }
    }

    if iface.stats.is_none() {
        iface.stats = crate::stats::counters::get_stats_from_name(&iface.name);
    }

    if iface.mtu.is_none() {
        iface.mtu = crate::os::linux::mtu::get_mtu(&iface.name);
    }
}

pub(crate) fn fill_interfaces(ifaces: &mut Vec<Interface>) {
    fill_from_netlink(ifaces, netlink::collect_interfaces());

    #[cfg(feature = "android-jni")]
    {
        let extras = super::api::collect_interface_extras(ifaces);

        for iface in ifaces.iter_mut() {
            finalize_interface(iface, extras.get(&iface.name));
        }
    }

    #[cfg(not(feature = "android-jni"))]
    {
        for iface in ifaces.iter_mut() {
            finalize_interface(iface);
        }
    }

    // Fill gateway info
    #[cfg(feature = "gateway")]
    {
        if let Ok(gateways) = netlink::collect_routes() {
            attach_gateways(ifaces, gateways, |row| NetworkDevice {
                mac_addr: row.mac.map(MacAddr::from_octets).unwrap_or(MacAddr::zero()),
                ipv4: row.gw_v4,
                ipv6: row.gw_v6,
            });
        }

        mark_default(
            ifaces,
            crate::net::ip::local_ip_addr(),
            None,
            get_system_dns_conf,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{InterfaceType, type_is_ambiguous};

    #[test]
    fn marks_ambiguous_types() {
        assert!(type_is_ambiguous(InterfaceType::Unknown));
        assert!(type_is_ambiguous(InterfaceType::UnknownWithValue(999)));
        assert!(type_is_ambiguous(InterfaceType::Ethernet));
        assert!(!type_is_ambiguous(InterfaceType::Tunnel));
    }
}
