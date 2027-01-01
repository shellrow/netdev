//! Per-address IPv6 state flags, normalized across platforms.

/// State flags for a single IPv6 address.
///
/// An unavailable flag is `false`. On iOS and tvOS all flags are `false`.
/// The same applies on Linux and Android when discovery falls back to
/// `getifaddrs` without netlink address flags.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Ipv6AddrFlags {
    /// The preferred lifetime has expired. Avoid this address for new connections.
    pub deprecated: bool,
    /// The OS marks the address as temporary.
    /// On Windows, netdev uses the randomized suffix as a hint.
    pub temporary: bool,
    /// Duplicate address detection is in progress.
    pub tentative: bool,
    /// Duplicate address detection failed.
    pub duplicated: bool,
    /// Linux or Android reports `IFA_F_PERMANENT`.
    /// This flag alone does not establish how the address was configured.
    pub permanent: bool,
}

// Platform dispatch for `get_ipv6_addr_flags`, called from `unix_interfaces()`.

#[cfg(target_os = "macos")]
pub(crate) use crate::os::darwin::ipv6_addr_flags::*;

#[cfg(any(target_os = "freebsd", target_os = "openbsd", target_os = "netbsd"))]
pub(crate) use crate::os::bsd::ipv6_addr_flags::*;

#[cfg(target_os = "illumos")]
pub(crate) use crate::os::illumos::ipv6_addr_flags::*;

// On Linux/Android flags come from netlink; this is only reached via the
// `unix_interfaces()` fallback when netlink is unavailable. The iOS and tvOS
// SDKs have no `SIOCGIFAFLAG_IN6` (`netinet6/in6_var.h` ships for macOS only).
#[cfg(any(
    target_os = "linux",
    target_os = "android",
    target_os = "ios",
    target_os = "tvos"
))]
pub(crate) fn get_ipv6_addr_flags(_ifname: &str, _addr: &std::net::Ipv6Addr) -> Ipv6AddrFlags {
    Ipv6AddrFlags::default()
}
