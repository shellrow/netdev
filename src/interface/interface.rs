use crate::interface::ipv6_addr_flags::Ipv6AddrFlags;
use crate::interface::state::OperState;
use crate::ipnet::{IpNet, Ipv4Net, Ipv6Net};
use crate::net::ip::{is_global_ip, is_global_ipv4, is_global_ipv6};
use crate::stats::counters::InterfaceStats;
use crate::{interface::types::InterfaceType, net::mac::MacAddr};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

#[cfg(feature = "gateway")]
use crate::net::device::NetworkDevice;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// A network interface.
///
/// Values are collected from platform-specific system APIs.
/// Some metadata is optional.
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Interface {
    /// OS interface index, or zero when unavailable.
    ///
    /// Several entries can share an index, and the OS can reuse indices after
    /// network changes. Keep the selected entry when working with a snapshot.
    pub index: u32,
    /// System name of the interface.
    ///
    /// On Unix-like systems this is usually a BSD or kernel name such as `eth0`, `en0`, or
    /// `wlan0`. On Windows this is the adapter name GUID string.
    pub name: String,
    /// Human-readable interface name, when the platform provides one.
    ///
    /// Examples include `Wi-Fi` or `Ethernet` on Windows and display names on macOS.
    /// This field is commonly `None` on Linux, Android, iOS, tvOS, and BSD systems.
    pub friendly_name: Option<String>,
    /// Adapter description, when the platform provides one.
    ///
    /// On Windows this is usually the adapter model or driver description.
    /// This field is generally `None` on non-Windows platforms.
    pub description: Option<String>,
    /// Interface classification.
    ///
    /// The value is derived from platform-specific type identifiers and may be
    /// `InterfaceType::Unknown` when the OS does not expose a recognizable type.
    pub if_type: InterfaceType,
    /// Link-layer address of the interface, when available.
    ///
    /// This field may be `None` for interfaces without a MAC address, for virtual interfaces,
    /// or on platforms that do not expose the address through the available APIs.
    pub mac_addr: Option<MacAddr>,
    /// IPv4 addresses assigned to the interface, including prefix length.
    ///
    /// The vector is empty when the interface has no IPv4 addresses or when they could not be read.
    pub ipv4: Vec<Ipv4Net>,
    /// IPv6 addresses assigned to the interface, including prefix length.
    ///
    /// The vector is empty when the interface has no IPv6 addresses or when they could not be read.
    pub ipv6: Vec<Ipv6Net>,
    /// IPv6 scope IDs aligned with entries in `Interface::ipv6`.
    ///
    /// Scope IDs are primarily relevant for link-local IPv6 addresses and may also be called
    /// zone indexes. A value can be `0` when no scope is needed or when the platform did not
    /// provide one.
    pub ipv6_scope_ids: Vec<u32>,
    /// Per-address IPv6 flags, aligned with entries in `Interface::ipv6`.
    pub ipv6_addr_flags: Vec<Ipv6AddrFlags>,
    /// Raw interface flags.
    ///
    /// Bit meanings are platform-specific.
    pub flags: u32,
    /// Operational state at the time the interface snapshot was collected.
    pub oper_state: OperState,
    /// Transmit link speed in bits per second.
    ///
    /// This field is usually available on Linux, Android, BSD, Apple targets, and Windows.
    /// It may be `None` for virtual adapters, unsupported drivers, or platforms that do not
    /// expose link speed.
    ///
    /// On macOS, collecting Wi-Fi transmit speed through CoreWLAN requires the
    /// `macos-wifi-tx-rate` feature, which is disabled by default and may perform
    /// synchronous IPC during discovery.
    pub transmit_speed: Option<u64>,
    /// Reported receive link speed in bits per second.
    ///
    /// Availability is platform- and driver-dependent. On macOS, CoreWLAN supplies
    /// only transmit speed, so enabling `macos-wifi-tx-rate` does not add receive speed.
    pub receive_speed: Option<u64>,
    /// Whether this interface was configured to auto-negotiate the link speed.
    ///
    /// It may be `None` if reading this information has not been implemented for a specific OS.
    pub auto_negotiate: Option<bool>,
    /// Whether this interface is configured to use DHCP for IPv4.
    ///
    /// This may be `None` if reading this information is not available on the
    /// current platform, not implemented, or not applicable to the interface.
    pub dhcp_v4_enabled: Option<bool>,
    /// Whether this interface is configured to use DHCP for IPv6.
    ///
    /// This may be `None` if reading this information is not available on the
    /// current platform, not implemented, or not applicable to the interface.
    pub dhcp_v6_enabled: Option<bool>,
    /// Traffic counters captured when the interface snapshot was collected.
    ///
    /// The counters are cumulative totals reported by the OS, typically since boot.
    /// See [`InterfaceStats`] for details.
    /// This field may be `None` when the current platform or adapter does not expose statistics.
    /// Use [`Interface::update_stats`] to refresh just the counters and timestamp.
    pub stats: Option<InterfaceStats>,
    /// Default gateway associated with this interface, when known.
    ///
    /// This field is available only with the `gateway` feature. It may be `None` when the
    /// interface has no gateway addresses or when the platform cannot obtain gateway
    /// information. If the gateway addresses are known but the link-layer address cannot be
    /// resolved, the device contains a zero MAC address.
    #[cfg(feature = "gateway")]
    pub gateway: Option<NetworkDevice>,
    /// DNS resolver addresses associated with this interface.
    ///
    /// This field is available only with the `gateway` feature. On platforms without
    /// per-interface resolver information, system resolvers are attached to the default
    /// interface and may include local stub resolver addresses.
    #[cfg(feature = "gateway")]
    pub dns_servers: Vec<IpAddr>,
    /// Maximum transmission unit in bytes, when available.
    ///
    /// This field may be `None` when the platform API does not provide the MTU or the lookup fails.
    pub mtu: Option<u32>,
    /// Whether this interface was identified as the default route.
    ///
    /// This field is available only with the `gateway` feature. A fallback
    /// [default interface](crate::default_interface) lookup can return an entry
    /// with this flag unset.
    #[cfg(feature = "gateway")]
    pub default: bool,
}

impl Interface {
    /// Returns the [default interface](crate::default_interface) with the original string errors.
    #[cfg(feature = "gateway")]
    #[deprecated(
        since = "1.0.0",
        note = "Use `netdev::default_interface()`, which returns `DefaultRouteError` on failure."
    )]
    pub fn default() -> Result<Interface, String> {
        super::default_interface().map_err(crate::route::DefaultRouteError::into_legacy_message)
    }

    /// Returns an empty placeholder interface.
    pub fn dummy() -> Interface {
        Interface {
            index: 0,
            name: String::new(),
            friendly_name: None,
            description: None,
            if_type: InterfaceType::Unknown,
            mac_addr: None,
            ipv4: Vec::new(),
            ipv6: Vec::new(),
            ipv6_scope_ids: Vec::new(),
            ipv6_addr_flags: Vec::new(),
            flags: 0,
            oper_state: OperState::Unknown,
            transmit_speed: None,
            receive_speed: None,
            auto_negotiate: None,
            dhcp_v4_enabled: None,
            dhcp_v6_enabled: None,
            stats: None,
            #[cfg(feature = "gateway")]
            gateway: None,
            #[cfg(feature = "gateway")]
            dns_servers: Vec::new(),
            mtu: None,
            #[cfg(feature = "gateway")]
            default: false,
        }
    }
    /// Returns `true` when the interface has the OS `UP` flag set.
    pub fn is_up(&self) -> bool {
        self.flags & (super::flags::IFF_UP as u32) != 0
    }
    /// Returns `true` when the interface is marked as loopback.
    pub fn is_loopback(&self) -> bool {
        self.flags & (super::flags::IFF_LOOPBACK as u32) != 0
    }
    /// Returns `true` when the interface is marked as point-to-point.
    pub fn is_point_to_point(&self) -> bool {
        self.flags & (super::flags::IFF_POINTOPOINT as u32) != 0
    }
    /// Returns `true` when the interface supports multicast according to its flags.
    pub fn is_multicast(&self) -> bool {
        self.flags & (super::flags::IFF_MULTICAST as u32) != 0
    }
    /// Returns `true` when the interface supports broadcast according to its flags.
    pub fn is_broadcast(&self) -> bool {
        self.flags & (super::flags::IFF_BROADCAST as u32) != 0
    }
    /// Returns `true` for interfaces that look like TUN-style point-to-point devices.
    ///
    /// This is a heuristic based on interface flags and is not guaranteed to identify every
    /// virtual tunnel interface on every platform.
    pub fn is_tun(&self) -> bool {
        self.is_up() && self.is_point_to_point() && !self.is_broadcast() && !self.is_loopback()
    }
    /// Returns `true` when the platform reports the interface as able to pass traffic.
    ///
    /// The exact definition depends on the operating system.
    pub fn is_running(&self) -> bool {
        super::flags::is_running(self)
    }
    /// Returns `true` when the interface appears to be backed by physical hardware.
    pub fn is_physical(&self) -> bool {
        use crate::net::db::oui;

        if self.if_type.is_known_virtual() {
            return false;
        }

        super::flags::is_physical_interface(self)
            && !oui::is_virtual_mac(&self.mac_addr.unwrap_or(MacAddr::zero()))
            && !oui::is_known_loopback_mac(&self.mac_addr.unwrap_or(MacAddr::zero()))
    }
    /// Returns the cached operational state.
    pub fn oper_state(&self) -> OperState {
        self.oper_state
    }
    /// Returns `true` when `Interface::oper_state` is `OperState::Up`.
    pub fn is_oper_up(&self) -> bool {
        self.oper_state == OperState::Up
    }
    /// Refreshes the operational state by name. The cached flags are unchanged,
    /// so [`Self::is_up`] and [`Self::is_oper_up`] can differ.
    pub fn update_oper_state(&mut self) {
        self.oper_state = super::state::operstate(&self.name);
    }
    /// Returns the IPv4 addresses assigned to this interface.
    ///
    /// Prefix lengths are discarded. Use `Interface::ipv4` when the network prefix is needed.
    pub fn ipv4_addrs(&self) -> Vec<Ipv4Addr> {
        self.ipv4.iter().map(|net| net.addr()).collect()
    }
    /// Returns the IPv6 host addresses assigned to this interface.
    ///
    /// Prefix lengths are discarded. Use `Interface::ipv6` when the network prefix is needed.
    pub fn ipv6_addrs(&self) -> Vec<Ipv6Addr> {
        self.ipv6.iter().map(|net| net.addr()).collect()
    }
    /// Returns all IPv4 and IPv6 host addresses assigned to this interface.
    ///
    /// Use [`Self::ip_addrs_with_prefix`] to include their prefix lengths.
    pub fn ip_addrs(&self) -> Vec<IpAddr> {
        self.ipv4
            .iter()
            .map(Ipv4Net::addr)
            .map(IpAddr::V4)
            .chain(self.ipv6.iter().map(|net| IpAddr::V6(net.addr())))
            .collect()
    }
    /// Returns all assigned host addresses with their original prefix lengths.
    ///
    /// IPv4 entries come first, preserving the stored order within each address family.
    pub fn ip_addrs_with_prefix(&self) -> Vec<IpNet> {
        self.ipv4
            .iter()
            .copied()
            .map(IpNet::V4)
            .chain(self.ipv6.iter().copied().map(IpNet::V6))
            .collect()
    }
    /// Returns `true` when at least one IPv4 address is present.
    pub fn has_ipv4(&self) -> bool {
        !self.ipv4.is_empty()
    }
    /// Returns `true` when at least one IPv6 address is present.
    pub fn has_ipv6(&self) -> bool {
        !self.ipv6.is_empty()
    }
    /// Returns `true` when at least one assigned IPv4 address appears globally routable.
    pub fn has_global_ipv4(&self) -> bool {
        self.ipv4.iter().any(|net| is_global_ipv4(&net.addr()))
    }
    /// Returns `true` when at least one assigned IPv6 address appears globally routable.
    pub fn has_global_ipv6(&self) -> bool {
        self.ipv6.iter().any(|net| is_global_ipv6(&net.addr()))
    }
    /// Returns `true` when at least one assigned IPv4 or IPv6 address appears globally routable.
    pub fn has_global_ip(&self) -> bool {
        self.has_global_ipv4() || self.has_global_ipv6()
    }
    /// Returns IPv4 addresses that appear globally routable.
    pub fn global_ipv4_addrs(&self) -> Vec<Ipv4Addr> {
        self.ipv4
            .iter()
            .map(Ipv4Net::addr)
            .filter(is_global_ipv4)
            .collect()
    }
    /// Returns IPv6 addresses that appear globally routable.
    pub fn global_ipv6_addrs(&self) -> Vec<Ipv6Addr> {
        self.ipv6
            .iter()
            .map(Ipv6Net::addr)
            .filter(is_global_ipv6)
            .collect()
    }
    /// Returns IPv4 and IPv6 addresses that appear globally routable.
    pub fn global_ip_addrs(&self) -> Vec<IpAddr> {
        self.ipv4
            .iter()
            .map(|net| IpAddr::V4(net.addr()))
            .chain(self.ipv6.iter().map(|net| IpAddr::V6(net.addr())))
            .filter(is_global_ip)
            .collect()
    }
    /// Refreshes `Interface::stats` for this interface.
    ///
    /// On supported platforms this updates the byte counters and timestamp with a new snapshot.
    /// Unavailable statistics replace the previous snapshot with `None`.
    /// Windows looks up the current adapter by index. Unix targets with counter support
    /// use the interface name. Either identifier may be reused after a network change.
    /// On Android, `android-jni` requires an initialized `ndk-context`.
    pub fn update_stats(&mut self) -> std::io::Result<()> {
        crate::stats::counters::update_interface_stats(self)
    }
}

#[cfg(test)]
mod tests {
    use crate::interface::interface::Interface;
    use crate::prelude::IpNet;
    use ipnet::{Ipv4Net, Ipv6Net};
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

    #[test]
    fn dummy_initializes_dhcp_state_as_unknown() {
        assert_eq!(Interface::dummy().dhcp_v4_enabled, None);
        assert_eq!(Interface::dummy().dhcp_v6_enabled, None);
    }

    #[test]
    fn ip_addrs_with_prefix_preserves_hosts_prefixes_and_order() {
        let mut itf = Interface::dummy();
        let v4_first = "198.51.100.42/25".parse().unwrap();
        let v4_second = "192.0.2.17/24".parse().unwrap();
        let v6_first = "2001:db8:2::abcd/64".parse().unwrap();
        let v6_second = "2001:db8:1::1234/96".parse().unwrap();
        itf.ipv4 = vec![v4_first, v4_second];
        itf.ipv6 = vec![v6_first, v6_second];

        assert_eq!(
            itf.ip_addrs_with_prefix(),
            [
                IpNet::V4(v4_first),
                IpNet::V4(v4_second),
                IpNet::V6(v6_first),
                IpNet::V6(v6_second),
            ]
        );
    }

    #[test]
    fn ip_addrs_with_prefix_handles_empty_address_families() {
        let mut itf = Interface::dummy();
        assert!(itf.ip_addrs_with_prefix().is_empty());

        let v4 = "192.0.2.17/24".parse().unwrap();
        itf.ipv4.push(v4);
        assert_eq!(itf.ip_addrs_with_prefix(), [IpNet::V4(v4)]);

        itf.ipv4.clear();
        let v6 = "2001:db8::1234/64".parse().unwrap();
        itf.ipv6.push(v6);
        assert_eq!(itf.ip_addrs_with_prefix(), [IpNet::V6(v6)]);
    }

    #[test]
    fn global_helpers_filter() {
        let mut itf = Interface::dummy();
        itf.ipv4 = vec![
            Ipv4Net::new(Ipv4Addr::new(10, 0, 0, 1), 8).unwrap(), // private
            Ipv4Net::new(Ipv4Addr::new(1, 1, 1, 1), 32).unwrap(), // global
        ];
        itf.ipv6 = vec![
            Ipv6Net::new(Ipv6Addr::LOCALHOST, 128).unwrap(), // loopback
            Ipv6Net::new("2606:4700:4700::1111".parse().unwrap(), 128).unwrap(), // global
        ];

        let globals = itf.global_ip_addrs();
        assert!(globals.contains(&IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1))));
        assert!(globals.contains(&IpAddr::V6("2606:4700:4700::1111".parse().unwrap())));
        assert!(!globals.contains(&IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1))));
        assert!(!globals.contains(&IpAddr::V6(Ipv6Addr::LOCALHOST)));
    }
}
