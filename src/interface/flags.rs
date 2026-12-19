//! Native interface flags and platform-specific status helpers.
//!
//! Flag constants have type `libc::c_int` on Unix and `u32` on Windows.
//! Unix also exposes `IFF_RUNNING`, and Linux exposes `IFF_LOWER_UP`.
//! Apple and BSD targets provide `get_interface_flags` for name-based queries.
//! Windows provides `is_connector_present` for index-based queries.

#[cfg(unix)]
pub use crate::os::unix::flags::{
    IFF_BROADCAST, IFF_LOOPBACK, IFF_MULTICAST, IFF_POINTOPOINT, IFF_RUNNING, IFF_UP, is_running,
};

#[cfg(target_os = "linux")]
pub use crate::os::linux::flags::{IFF_LOWER_UP, is_physical_interface};

#[cfg(target_os = "android")]
pub use crate::os::android::flags::is_physical_interface;

#[cfg(target_vendor = "apple")]
pub use crate::os::darwin::flags::{get_interface_flags, is_physical_interface};

#[cfg(target_os = "windows")]
pub use crate::os::windows::flags::{
    IFF_BROADCAST, IFF_LOOPBACK, IFF_MULTICAST, IFF_POINTOPOINT, IFF_UP, is_connector_present,
    is_physical_interface, is_running,
};

#[cfg(any(target_os = "freebsd", target_os = "openbsd", target_os = "netbsd"))]
pub use crate::os::bsd::flags::{get_interface_flags, is_physical_interface};

#[cfg(target_os = "illumos")]
pub use crate::os::illumos::flags::is_physical_interface;
