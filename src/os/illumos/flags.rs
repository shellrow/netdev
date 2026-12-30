use crate::interface::interface::Interface;

/// Estimates whether the interface is physical from its status and link flags.
/// Virtual NICs and IPMP interfaces can also pass this check.
pub fn is_physical_interface(interface: &Interface) -> bool {
    interface.is_up() && interface.is_running() && !interface.is_tun() && !interface.is_loopback()
}
