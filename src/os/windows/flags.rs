use crate::interface::interface::Interface;
use windows_sys::Win32::NetworkManagement::IpHelper::{GetIfEntry2, MIB_IF_ROW2};
use windows_sys::Win32::Networking::WinSock as ws;

/// The interface is up.
pub const IFF_UP: u32 = ws::IFF_UP;
/// The interface supports broadcast.
pub const IFF_BROADCAST: u32 = ws::IFF_BROADCAST;
/// The interface is a loopback device.
pub const IFF_LOOPBACK: u32 = ws::IFF_LOOPBACK;
/// The interface uses a point-to-point link.
pub const IFF_POINTOPOINT: u32 = ws::IFF_POINTTOPOINT;
/// The interface supports multicast.
pub const IFF_MULTICAST: u32 = ws::IFF_MULTICAST;

const IFF_CONNECTOR_PRESENT: u8 = 0b0000_0100;

/// Estimates whether the adapter is physical from its connector status and flags.
pub fn is_physical_interface(interface: &Interface) -> bool {
    is_connector_present(interface.index)
        || (interface.is_up()
            && interface.is_running()
            && !interface.is_tun()
            && !interface.is_loopback())
}

/// Uses `IFF_UP` as the running state on Windows.
pub fn is_running(interface: &Interface) -> bool {
    interface.is_up()
}

/// Returns whether the adapter reports a physical connector.
/// Returns `false` if Windows cannot retrieve the adapter entry.
pub fn is_connector_present(if_index: u32) -> bool {
    let mut row = MIB_IF_ROW2 {
        InterfaceIndex: if_index,
        ..Default::default()
    };
    // SAFETY: The initialized row is writable and remains live throughout the call.
    if unsafe { GetIfEntry2(&mut row) } != 0 {
        return false;
    }
    row.InterfaceAndOperStatusFlags._bitfield & IFF_CONNECTOR_PRESENT != 0
}
