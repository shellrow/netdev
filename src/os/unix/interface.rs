use std::ffi::CString;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::os::raw::c_char;

use super::sockaddr::{SockaddrRef, netmask_ip_autolen, sockaddr_len, try_mac_from_raw};
use crate::interface::interface::Interface;
use crate::interface::ipv6_addr_flags::get_ipv6_addr_flags;
use crate::interface::mtu::get_mtu;
use crate::interface::state::OperState;
use crate::ipnet::{Ipv4Net, Ipv6Net};
use crate::os::unix::types::{get_interface_type, interface_name_from_ptr};
use crate::stats::counters::{InterfaceStats, get_stats};

// `libc::ifaddrs::ifa_flags` is `u64` on illumos but `u32` on every other unix target this
// crate supports (Linux, Android, Apple, the BSDs). `Interface::flags` and
// `OperState::from_if_flags` are both `u32`, so this normalizes at the one call site below
// rather than widening those public types for one platform. Truncation only drops
// illumos's extended (>31-bit) flag bits (e.g. `IFF_TEMPORARY`, `IFF_DUPLICATE`), which
// `Interface::flags` was never able to represent on any platform anyway; illumos code that
// needs those reads full 64-bit flags directly via `SIOCGLIFFLAGS` instead (see
// `crate::os::illumos::ipv6_addr_flags` and `crate::os::illumos::state`).
#[cfg(target_os = "illumos")]
#[inline]
fn ifa_flags_u32(f: u64) -> u32 {
    f as u32
}

#[cfg(not(target_os = "illumos"))]
#[inline]
fn ifa_flags_u32(f: u32) -> u32 {
    f
}

struct IfAddrs {
    head: *mut libc::ifaddrs,
    free: unsafe extern "C" fn(*mut libc::ifaddrs),
}

impl Drop for IfAddrs {
    fn drop(&mut self) {
        // SAFETY: We own the original list head and its matching release function.
        unsafe { (self.free)(self.head) };
    }
}

/// Populate the empty destination supplied by the platform backend.
pub(crate) fn unix_interfaces(ifaces: &mut Vec<Interface>) {
    #[cfg(not(target_os = "android"))]
    use libc::{freeifaddrs, getifaddrs};
    #[cfg(target_os = "android")]
    let Some((getifaddrs, freeifaddrs)) = crate::os::android::get_libc_ifaddrs() else {
        return;
    };

    // SAFETY: Both functions come from the same libc, including on Android.
    unsafe { unix_interfaces_inner(ifaces, getifaddrs, freeifaddrs) };
}

/// # Safety
/// On success, `getifaddrs` must transfer a valid native list whose entries and
/// referenced data stay readable until released by the paired `freeifaddrs`.
unsafe fn unix_interfaces_inner(
    ifaces: &mut Vec<Interface>,
    getifaddrs: unsafe extern "C" fn(*mut *mut libc::ifaddrs) -> libc::c_int,
    freeifaddrs: unsafe extern "C" fn(*mut libc::ifaddrs),
) {
    debug_assert!(ifaces.is_empty());
    let mut head = std::ptr::null_mut();
    // SAFETY: The callback receives a writable output slot. Only success transfers ownership.
    if unsafe { getifaddrs(&mut head) } != 0 {
        return;
    }
    // Consume the list before the index and link-speed queries below.
    collect_rows(
        ifaces,
        IfAddrs {
            head,
            free: freeifaddrs,
        },
    );
    for iface in ifaces {
        if iface.index == 0 {
            iface.index = if_nametoindex_or_zero(&iface.name);
        }

        #[cfg(any(
            target_os = "macos",
            target_os = "ios",
            target_os = "tvos",
            target_os = "freebsd",
            target_os = "openbsd",
            target_os = "netbsd"
        ))]
        if let Ok(ls) = crate::os::unix::link_speed::get_link_speed(&iface.name) {
            iface.transmit_speed = ls.bps;
            iface.receive_speed = ls.bps;
            iface.auto_negotiate = Some(ls.auto_negotiate);
        }
    }
}

fn collect_rows(ifaces: &mut Vec<Interface>, list: IfAddrs) {
    let mut addr = list.head;
    while !addr.is_null() {
        // SAFETY: The list owns every entry and its native data throughout traversal.
        let addr_ref: &libc::ifaddrs = unsafe { &*addr };
        if addr_ref.ifa_name.is_null() {
            addr = addr_ref.ifa_next;
            continue;
        }
        let if_type = get_interface_type(addr_ref);
        let c_str = addr_ref.ifa_name as *const c_char;
        let name = interface_name_from_ptr(c_str);
        let if_index = if_nametoindex_or_zero(&name);
        let addr_len_opt = unsafe { sockaddr_len(addr_ref.ifa_addr) };
        let (mac, ip, mut ipv6_scope_id) = match addr_len_opt {
            Some(addr_len) => {
                let mac = unsafe {
                    try_mac_from_raw(addr_ref.ifa_addr as *const libc::sockaddr, addr_len)
                };
                let (ip, scope) = unsafe {
                    match SockaddrRef::from_raw(
                        addr_ref.ifa_addr as *const libc::sockaddr,
                        addr_len,
                    ) {
                        Some(sa_ref) => {
                            let ip = sa_ref.to_ip();
                            let scope = sa_ref.to_ipv6_scope();
                            (Some(ip), scope)
                        }
                        None => (None, None),
                    }
                };

                (mac, ip, scope)
            }
            None => (None, None, None),
        };
        let netmask: Option<IpAddr> =
            unsafe { netmask_ip_autolen(addr_ref.ifa_netmask as *const libc::sockaddr, ip) };
        let stats: Option<InterfaceStats> = get_stats(Some(addr_ref), &name);
        let mut ini_ipv4: Option<Ipv4Net> = None;
        let mut ini_ipv6: Option<Ipv6Net> = None;
        if let Some(ip) = ip {
            match ip {
                IpAddr::V4(ipv4) => {
                    let netmask: Ipv4Addr = match netmask {
                        Some(netmask) => match netmask {
                            IpAddr::V4(netmask) => netmask,
                            IpAddr::V6(_) => Ipv4Addr::UNSPECIFIED,
                        },
                        None => Ipv4Addr::UNSPECIFIED,
                    };
                    match Ipv4Net::with_netmask(ipv4, netmask) {
                        Ok(ipv4_net) => ini_ipv4 = Some(ipv4_net),
                        Err(_) => {}
                    }
                }
                IpAddr::V6(ipv6) => {
                    let netmask: Ipv6Addr = match netmask {
                        Some(netmask) => match netmask {
                            IpAddr::V4(_) => Ipv6Addr::UNSPECIFIED,
                            IpAddr::V6(netmask) => netmask,
                        },
                        None => Ipv6Addr::UNSPECIFIED,
                    };
                    match Ipv6Net::with_netmask(ipv6, netmask) {
                        Ok(ipv6_net) => {
                            let scope_id = resolve_ipv6_scope_id(&ipv6, ipv6_scope_id, if_index);
                            ini_ipv6 = Some(ipv6_net);
                            ipv6_scope_id = Some(scope_id);
                        }
                        Err(_) => {}
                    };
                }
            }
        }

        // Check if there is already an interface with this name (since getifaddrs returns one
        // entry per address, so if the interface has multiple addresses, it returns multiple entries).
        // If so, add the IP addresses from the current entry into the existing interface. Otherwise, add a new interface.
        if let Some(iface) = ifaces.iter_mut().find(|iface| iface.name == name) {
            if let Some(mac) = mac {
                iface.mac_addr = Some(mac);
            }
            if iface.if_type == crate::prelude::InterfaceType::Unknown {
                iface.if_type = if_type;
            }
            if iface.mtu.is_none() {
                iface.mtu = get_mtu(addr_ref, &name);
            }
            if iface.stats.is_none() {
                iface.stats = stats;
            }
            if let Some(ipv4_addr) = ini_ipv4 {
                push_ipv4(&mut iface.ipv4, ipv4_addr);
            }
            if let (Some(ipv6_addr), Some(scope_id)) = (ini_ipv6, ipv6_scope_id) {
                let af = get_ipv6_addr_flags(&iface.name, &ipv6_addr.addr());
                push_ipv6(
                    &mut iface.ipv6,
                    &mut iface.ipv6_scope_ids,
                    &mut iface.ipv6_addr_flags,
                    ipv6_addr,
                    scope_id,
                    af,
                );
            }
        } else {
            let mtu = get_mtu(addr_ref, &name);
            let ini_ipv6_flags = match ini_ipv6.as_ref() {
                Some(ipv6_addr) => vec![get_ipv6_addr_flags(&name, &ipv6_addr.addr())],
                None => Vec::new(),
            };

            let interface: Interface = Interface {
                index: if_index,
                name,
                friendly_name: None,
                description: None,
                if_type,
                mac_addr: mac,
                ipv4: match ini_ipv4 {
                    Some(ipv4_addr) => vec![ipv4_addr],
                    None => Vec::new(),
                },
                ipv6: match ini_ipv6 {
                    Some(ipv6_addr) => vec![ipv6_addr],
                    None => Vec::new(),
                },
                ipv6_scope_ids: match ini_ipv6.and(ipv6_scope_id) {
                    Some(scope_id) => vec![scope_id],
                    None => Vec::new(),
                },
                ipv6_addr_flags: ini_ipv6_flags,
                flags: ifa_flags_u32(addr_ref.ifa_flags),
                oper_state: OperState::from_if_flags(ifa_flags_u32(addr_ref.ifa_flags)),
                transmit_speed: None,
                receive_speed: None,
                auto_negotiate: None,
                dhcp_v4_enabled: None,
                dhcp_v6_enabled: None,
                stats,
                #[cfg(feature = "gateway")]
                gateway: None,
                #[cfg(feature = "gateway")]
                dns_servers: Vec::new(),
                mtu,
                #[cfg(feature = "gateway")]
                default: false,
            };
            ifaces.push(interface);
        }
        addr = addr_ref.ifa_next;
    }
}

fn push_ipv4(v: &mut Vec<Ipv4Net>, net: Ipv4Net) -> bool {
    if v.iter()
        .any(|existing| existing.addr() == net.addr() && existing.prefix_len() == net.prefix_len())
    {
        return false;
    }
    v.push(net);
    true
}

fn push_ipv6(
    addrs: &mut Vec<Ipv6Net>,
    scope_ids: &mut Vec<u32>,
    addr_flags: &mut Vec<crate::interface::ipv6_addr_flags::Ipv6AddrFlags>,
    net: Ipv6Net,
    scope_id: u32,
    flags: crate::interface::ipv6_addr_flags::Ipv6AddrFlags,
) -> bool {
    if addrs
        .iter()
        .any(|existing| existing.addr() == net.addr() && existing.prefix_len() == net.prefix_len())
    {
        return false;
    }
    addrs.push(net);
    scope_ids.push(scope_id);
    addr_flags.push(flags);
    true
}

fn if_nametoindex_or_zero(name: &str) -> u32 {
    match CString::new(name.as_bytes()) {
        Ok(name) => unsafe { libc::if_nametoindex(name.as_ptr()) },
        Err(_) => 0,
    }
}

fn resolve_ipv6_scope_id(addr: &Ipv6Addr, raw_scope_id: Option<u32>, if_index: u32) -> u32 {
    match raw_scope_id {
        Some(scope_id) if scope_id != 0 => scope_id,
        _ if addr.is_unicast_link_local() => if_index,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::resolve_ipv6_scope_id;
    use std::net::Ipv6Addr;

    #[test]
    fn failed_enumeration_returns_empty_without_freeing_a_list() {
        use std::sync::atomic::{AtomicBool, Ordering};

        static FREED: AtomicBool = AtomicBool::new(false);
        extern "C" fn fail(_: *mut *mut libc::ifaddrs) -> libc::c_int {
            -1
        }
        extern "C" fn record_free(_: *mut libc::ifaddrs) {
            FREED.store(true, Ordering::Relaxed);
        }
        let mut rows = Vec::with_capacity(1);
        let storage = (rows.as_ptr(), rows.capacity());
        // SAFETY: The failing callback transfers no list.
        unsafe { super::unix_interfaces_inner(&mut rows, fail, record_free) };
        assert!(rows.is_empty());
        assert_eq!((rows.as_ptr(), rows.capacity()), storage);
        assert!(!FREED.load(Ordering::Relaxed));
    }

    #[test]
    fn a_list_with_no_usable_entries_is_still_released() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        static RELEASES: AtomicUsize = AtomicUsize::new(0);
        unsafe extern "C" fn unnamed(out: *mut *mut libc::ifaddrs) -> libc::c_int {
            // SAFETY: A zeroed ifaddrs has null name and next pointers. The caller
            // supplies a writable slot and transfers this allocation to release.
            unsafe { *out = Box::into_raw(Box::new(std::mem::zeroed())) };
            0
        }
        unsafe extern "C" fn release(head: *mut libc::ifaddrs) {
            RELEASES.fetch_add(1, Ordering::Relaxed);
            // SAFETY: This is the original allocation from unnamed.
            drop(unsafe { Box::from_raw(head) });
        }

        let mut rows = Vec::new();
        // SAFETY: The callbacks own and release the same single-entry list.
        unsafe { super::unix_interfaces_inner(&mut rows, unnamed, release) };
        assert!(rows.is_empty());
        assert_eq!(rows.capacity(), 0);
        assert_eq!(RELEASES.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn duplicate_ipv6_keeps_first_metadata_and_preserves_alignment() {
        use crate::interface::ipv6_addr_flags::Ipv6AddrFlags;

        let local = "fe80::1/64".parse().unwrap();
        let global = "2001:db8::1/64".parse().unwrap();
        let temporary = Ipv6AddrFlags {
            temporary: true,
            ..Default::default()
        };
        let unknown = Ipv6AddrFlags::default();
        let mut addresses = Vec::new();
        let mut scopes = Vec::new();
        let mut flags = Vec::new();
        let mut push = |net, scope, metadata| {
            super::push_ipv6(
                &mut addresses,
                &mut scopes,
                &mut flags,
                net,
                scope,
                metadata,
            )
        };
        assert!(push(local, 7, temporary));
        assert!(!push(local, 9, unknown));
        assert!(push(global, 0, unknown));
        assert_eq!(addresses, [local, global]);
        assert_eq!(scopes, [7, 0]);
        assert_eq!(flags, [temporary, unknown]);
    }

    #[test]
    fn preserves_non_zero_ipv6_scope_id() {
        let addr = "fe80::1".parse::<Ipv6Addr>().unwrap();
        assert_eq!(resolve_ipv6_scope_id(&addr, Some(9), 3), 9);
    }

    #[test]
    fn derives_link_local_scope_from_interface_index() {
        let addr = "fe80::1".parse::<Ipv6Addr>().unwrap();
        assert_eq!(resolve_ipv6_scope_id(&addr, None, 7), 7);
        assert_eq!(resolve_ipv6_scope_id(&addr, Some(0), 7), 7);
    }

    #[test]
    fn keeps_global_ipv6_scope_id_zero() {
        let addr = "2001:db8::1".parse::<Ipv6Addr>().unwrap();
        assert_eq!(resolve_ipv6_scope_id(&addr, None, 7), 0);
        assert_eq!(resolve_ipv6_scope_id(&addr, Some(0), 7), 0);
    }

    #[test]
    fn ipv6_addr_flags_aligned_with_addrs() {
        let mut ifaces = Vec::new();
        super::unix_interfaces(&mut ifaces);
        for iface in &ifaces {
            assert_eq!(
                iface.ipv6.len(),
                iface.ipv6_addr_flags.len(),
                "ipv6_addr_flags length mismatch for {}",
                iface.name
            );
            assert_eq!(
                iface.ipv6.len(),
                iface.ipv6_scope_ids.len(),
                "ipv6_scope_ids length mismatch for {}",
                iface.name
            );
        }
    }
}

#[cfg(all(
    test,
    any(
        target_vendor = "apple",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd"
    )
))]
mod link_stats_tests {
    use super::unix_interfaces_inner;
    use std::mem::zeroed;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static RELEASES: AtomicUsize = AtomicUsize::new(0);

    // The first field allows the fake freeifaddrs to recover the owned fixture.
    #[repr(C)]
    struct Fixture {
        entries: [libc::ifaddrs; 4],
        addresses: [libc::sockaddr_storage; 4],
        data: libc::if_data,
    }

    unsafe fn make_list(out: *mut *mut libc::ifaddrs, link_first: bool) -> libc::c_int {
        let mut fixture: Box<Fixture> = Box::new(unsafe { zeroed() });
        fixture.data.ifi_type = 6;
        fixture.data.ifi_mtu = 1500;
        fixture.data.ifi_ibytes = 123;
        fixture.data.ifi_obytes = 0;
        let families = if link_first {
            [libc::AF_LINK, libc::AF_INET, libc::AF_INET, libc::AF_INET6]
        } else {
            [libc::AF_INET, libc::AF_INET, libc::AF_INET6, libc::AF_LINK]
        };
        for (i, family) in families.into_iter().enumerate() {
            fixture.addresses[i].ss_family = family as _;
            fixture.addresses[i].ss_len = match family {
                libc::AF_LINK => size_of::<libc::sockaddr_dl>(),
                libc::AF_INET => size_of::<libc::sockaddr_in>(),
                _ => size_of::<libc::sockaddr_in6>(),
            } as _;
            // Interleave a second interface whose link data is unavailable.
            let name = if i == 1 {
                c"netdev-other"
            } else {
                c"netdev-test"
            };
            fixture.entries[i].ifa_name = name.as_ptr().cast_mut();
        }

        // Build the links after transferring ownership so they remain valid until free_list.
        let raw = Box::into_raw(fixture);
        // SAFETY: raw is the only handle to this allocation. Each pointer targets
        // a distinct field and free_list recovers the box from the first entry.
        unsafe {
            for (i, family) in families.into_iter().enumerate() {
                (*raw).entries[i].ifa_addr = (&raw mut (*raw).addresses[i]).cast();
                if family == libc::AF_LINK {
                    (*raw).entries[i].ifa_data = (&raw mut (*raw).data).cast();
                }
                if i + 1 < families.len() {
                    (*raw).entries[i].ifa_next = &raw mut (*raw).entries[i + 1];
                }
            }
            *out = raw.cast();
        }
        0
    }

    unsafe extern "C" fn link_first(out: *mut *mut libc::ifaddrs) -> libc::c_int {
        unsafe { make_list(out, true) }
    }

    unsafe extern "C" fn link_last(out: *mut *mut libc::ifaddrs) -> libc::c_int {
        unsafe { make_list(out, false) }
    }

    unsafe extern "C" fn free_list(addrs: *mut libc::ifaddrs) {
        RELEASES.fetch_add(1, Ordering::Relaxed);
        // SAFETY: make_list transferred the box via its first field.
        drop(unsafe { Box::from_raw(addrs.cast::<Fixture>()) });
    }

    #[test]
    fn enumeration_preserves_link_stats_in_both_address_orders() {
        // Four native records produce only two rows, even with the link record last.
        let mut ifaces = Vec::with_capacity(2);
        let storage = (ifaces.as_ptr(), ifaces.capacity());
        for get_list in [link_first, link_last] {
            ifaces.clear();
            let before = RELEASES.load(Ordering::Relaxed);
            // SAFETY: Both callbacks transfer a Fixture owned by free_list.
            unsafe { unix_interfaces_inner(&mut ifaces, get_list, free_list) };
            assert_eq!(RELEASES.load(Ordering::Relaxed), before + 1);
            assert_eq!((ifaces.as_ptr(), ifaces.capacity()), storage);
            assert_eq!(ifaces.len(), 2);
            assert_eq!(ifaces[0].name, "netdev-test");
            assert_eq!(ifaces[0].ipv4.len(), 1);
            assert_eq!(ifaces[0].ipv6.len(), 1);
            assert_eq!(ifaces[0].ipv6_scope_ids, [0]);
            assert_eq!(ifaces[0].ipv6_addr_flags.len(), 1);
            assert_eq!(ifaces[1].name, "netdev-other");
            assert!(ifaces[1].stats.is_none());
            assert!(ifaces[1].mtu.is_none());
            assert_eq!(ifaces[0].if_type, crate::prelude::InterfaceType::Ethernet);
            assert_eq!(ifaces[0].mtu, Some(1500));
            let stats = ifaces[0].stats.as_ref().unwrap();
            assert_eq!((stats.rx_bytes, stats.tx_bytes), (123, 0));
            assert!(stats.timestamp.is_some());
        }
    }
}
