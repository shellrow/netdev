pub mod arp;
#[cfg(not(target_os = "android"))]
mod dhcp;
#[cfg(not(target_os = "android"))]
pub mod flags;
#[cfg(feature = "gateway")]
pub(crate) mod gateway;
#[cfg(not(target_os = "android"))]
pub mod interface;
pub mod ipv6_addr_flags;
pub mod mtu;
#[cfg(not(target_os = "android"))]
pub mod netlink;
pub(crate) mod netlink_data;
pub(crate) mod netlink_io;
#[cfg(not(target_os = "android"))]
#[cfg(feature = "gateway")]
pub mod procfs;
#[cfg(not(target_os = "android"))]
pub mod state;
#[cfg(not(target_os = "android"))]
pub mod sysfs;

/// A sysfs lookup requires a single, nonempty directory name.
pub(crate) fn is_valid_sysfs_name(name: &str) -> bool {
    !matches!(name, "" | "." | "..") && !name.contains(['/', '\0'])
}

#[cfg(test)]
mod tests {
    use super::is_valid_sysfs_name;

    #[test]
    fn sysfs_names_are_single_components() {
        for name in ["", ".", "..", "/lo", "dev/lo", "lo/", "lo\0x"] {
            assert!(!is_valid_sysfs_name(name), "{name:?}");
        }
        for name in ["lo", "eth0.12", "br-vm", "網0"] {
            assert!(is_valid_sysfs_name(name), "{name:?}");
        }
    }
}
