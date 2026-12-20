use netlink_packet_route::address::{AddressAttribute, AddressMessage};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use crate::interface::state::OperState;
use crate::ipnet::{Ipv4Net, Ipv6Net};
use crate::os::unix::interface::unix_interfaces;
use crate::stats::counters::InterfaceStats;
use crate::{Interface, MacAddr};

pub(crate) struct IfRow {
    pub index: u32,
    pub name: String,
    pub mac: Option<[u8; 6]>,
    pub ipv4: Vec<(Ipv4Addr, u8)>,
    pub ipv6: Vec<(Ipv6Addr, u8)>,
    pub ipv6_addr_flags: Vec<u32>,
    pub flags: u32,
    pub mtu: Option<u32>,
    #[cfg(target_os = "android")]
    pub if_type: crate::interface::types::InterfaceType,
    pub stats: Option<InterfaceStats>,
}

/// Commit rows only after the platform has finished its fallible netlink reads.
/// Android can return successful link-only rows when the address dump fails.
pub(crate) fn fill_from_netlink(ifaces: &mut Vec<Interface>, result: std::io::Result<Vec<IfRow>>) {
    let Ok(rows) = result else {
        unix_interfaces(ifaces);
        return;
    };

    for row in rows {
        let mut iface = Interface {
            index: row.index,
            name: row.name,
            #[cfg(target_os = "android")]
            if_type: row.if_type,
            mac_addr: row.mac.map(MacAddr::from_octets),
            flags: row.flags,
            oper_state: OperState::from_if_flags(row.flags),
            stats: row.stats,
            mtu: row.mtu,
            ..Interface::dummy()
        };
        for (addr, prefix) in row.ipv4 {
            if let Ok(net) = Ipv4Net::new(addr, prefix)
                && !iface.ipv4.contains(&net)
            {
                iface.ipv4.push(net);
            }
        }
        for (i, (addr, prefix)) in row.ipv6.into_iter().enumerate() {
            let Ok(net) = Ipv6Net::new(addr, prefix) else {
                continue;
            };
            if iface.ipv6.contains(&net) {
                continue;
            }
            let scope = if addr.is_unicast_link_local() {
                row.index
            } else {
                0
            };
            let raw = row.ipv6_addr_flags.get(i).copied().unwrap_or(0);
            iface.ipv6.push(net);
            iface.ipv6_scope_ids.push(scope);
            iface
                .ipv6_addr_flags
                .push(super::ipv6_addr_flags::from_netlink_flags(raw));
        }
        ifaces.push(iface);
    }
}

pub(crate) fn ip_from_addr(addr: &AddressMessage) -> Option<(IpAddr, u8, u32)> {
    let mut local = None;
    let mut address = None;
    let mut flags = u32::from(addr.header.flags.bits());
    for attribute in &addr.attributes {
        match attribute {
            AddressAttribute::Local(ip) => local = Some(*ip),
            AddressAttribute::Address(ip) => address = Some(*ip),
            AddressAttribute::Flags(value) => flags = value.bits(),
            _ => {}
        }
    }
    // IFA_ADDRESS is the peer address on point-to-point links. IFA_LOCAL must win
    // regardless of attribute order, while IPv6 commonly supplies only IFA_ADDRESS.
    local
        .or(address)
        .map(|ip| (ip, addr.header.prefix_len, flags))
}

pub(crate) fn stats_from_link(
    link: &netlink_packet_route::link::LinkMessage,
) -> Option<crate::stats::counters::InterfaceStats> {
    use netlink_packet_route::link::LinkAttribute;
    let mut fallback = None;
    let counters = link
        .attributes
        .iter()
        .find_map(|attribute| match attribute {
            LinkAttribute::Stats64(stats) => Some((stats.rx_bytes, stats.tx_bytes)),
            // Linux can still read full-width sysfs counters when Stats64 is absent.
            LinkAttribute::Stats(stats) if cfg!(target_os = "android") => {
                fallback = Some((u64::from(stats.rx_bytes), u64::from(stats.tx_bytes)));
                None
            }
            _ => None,
        })
        .or(fallback)?;
    Some(crate::stats::counters::InterfaceStats {
        rx_bytes: counters.0,
        tx_bytes: counters.1,
        timestamp: Some(std::time::SystemTime::now()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use netlink_packet_route::{
        address::AddressFlags,
        link::{LinkAttribute, LinkMessage, Stats, Stats64},
    };

    #[test]
    fn fills_link_only_and_addressed_rows_in_order_without_replacing_storage() {
        let link = |index| IfRow {
            index,
            name: format!("test{index}"),
            mac: None,
            ipv4: Vec::new(),
            ipv6: Vec::new(),
            ipv6_addr_flags: Vec::new(),
            flags: 0,
            mtu: Some(1500),
            #[cfg(target_os = "android")]
            if_type: crate::interface::types::InterfaceType::Tunnel,
            stats: None,
        };
        let mut row = link(7);
        let name = row.name.as_ptr();
        let v4 = Ipv4Addr::new(192, 0, 2, 1);
        row.ipv4 = vec![(v4, 33), (v4, 24), (v4, 24), (v4, 32)];
        let local = "fe80::1".parse().unwrap();
        let global = "2001:db8::1".parse().unwrap();
        row.ipv6 = vec![(local, 129), (local, 64), (local, 64), (global, 64)];
        // The invalid and duplicate entries must not shift the remaining metadata.
        row.ipv6_addr_flags = vec![0x40, 0x01, 0x20, 0x80];

        let mut rows = Vec::with_capacity(2);
        let storage = (rows.as_ptr(), rows.capacity());
        fill_from_netlink(&mut rows, Ok(vec![link(9), row]));
        assert_eq!((rows.as_ptr(), rows.capacity()), storage);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].index, 9);
        assert!(rows[0].ipv4.is_empty() && rows[0].ipv6.is_empty());
        assert_eq!(rows[0].mtu, Some(1500));
        #[cfg(target_os = "android")]
        assert_eq!(
            rows[0].if_type,
            crate::interface::types::InterfaceType::Tunnel
        );
        let row = &rows[1];
        assert_eq!(row.name.as_ptr(), name);
        assert_eq!(
            row.ipv4,
            [Ipv4Net::new(v4, 24).unwrap(), Ipv4Net::new(v4, 32).unwrap()]
        );
        assert_eq!(
            row.ipv6,
            [
                Ipv6Net::new(local, 64).unwrap(),
                Ipv6Net::new(global, 64).unwrap()
            ]
        );
        assert_eq!(row.ipv6_scope_ids, [7, 0]);
        assert_eq!(row.ipv6_addr_flags.len(), 2);
        assert!(row.ipv6_addr_flags[0].temporary);
        assert!(row.ipv6_addr_flags[1].permanent);
    }

    #[test]
    fn local_address_wins_in_both_attribute_orders() {
        let local = "192.0.2.1".parse().unwrap();
        let peer = "192.0.2.2".parse().unwrap();
        let mut message = AddressMessage::default();
        message.header.prefix_len = 32;
        message.attributes = vec![
            AddressAttribute::Local(local),
            AddressAttribute::Address(peer),
        ];
        assert_eq!(ip_from_addr(&message), Some((local, 32, 0)));
        message.attributes.reverse();
        assert_eq!(ip_from_addr(&message), Some((local, 32, 0)));
    }

    #[test]
    fn falls_back_to_address_and_preserves_extended_flags() {
        let ip = "2001:db8::1".parse().unwrap();
        let mut message = AddressMessage::default();
        message.header.prefix_len = 64;
        message.attributes = vec![
            AddressAttribute::Address(ip),
            AddressAttribute::Flags(AddressFlags::from_bits_retain(0x200)),
        ];
        assert_eq!(ip_from_addr(&message), Some((ip, 64, 0x200)));
        message.attributes.pop();
        assert_eq!(ip_from_addr(&message), Some((ip, 64, 0)));
        message.attributes.clear();
        assert_eq!(ip_from_addr(&message), None);
    }

    #[test]
    fn prefers_64_bit_statistics_in_both_attribute_orders() {
        let mut short = Stats::default();
        short.rx_bytes = 1;
        short.tx_bytes = 2;
        let mut wide = Stats64::default();
        wide.rx_bytes = u64::from(u32::MAX) + 2;
        wide.tx_bytes = u64::from(u32::MAX) + 3;
        let mut link = LinkMessage::default();
        link.attributes = vec![LinkAttribute::Stats(short), LinkAttribute::Stats64(wide)];
        for _ in 0..2 {
            let stats = stats_from_link(&link).unwrap();
            assert_eq!(stats.rx_bytes, u64::from(u32::MAX) + 2);
            assert_eq!(stats.tx_bytes, u64::from(u32::MAX) + 3);
            link.attributes.reverse();
        }
        link.attributes.pop();
        let counters = stats_from_link(&link).map(|stats| (stats.rx_bytes, stats.tx_bytes));
        if cfg!(target_os = "android") {
            assert_eq!(counters, Some((1, 2)));
        } else {
            assert_eq!(counters, None);
        }
        link.attributes.clear();
        assert_eq!(stats_from_link(&link), None);
    }
}
