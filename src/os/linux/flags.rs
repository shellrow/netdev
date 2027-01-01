use crate::interface::interface::Interface;
pub use libc::IFF_LOWER_UP;

/// Checks for a non-loopback interface with a device link outside the virtual device tree.
pub fn is_physical_interface(interface: &Interface) -> bool {
    !interface.is_loopback() && !super::sysfs::is_virtual_interface(&interface.name)
}
