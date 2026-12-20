//! Cross-platform library for enumerating network interfaces and their addresses, link properties, and traffic counters.
//!
//! [`interfaces`] captures a snapshot before iteration begins. Use [`interfaces_into`]
//! to reuse a vector across snapshots. Metadata availability depends on the OS and driver.
//! Discovery is synchronous and may perform file, socket, and system service calls.
//! On iOS and tvOS it can wait up to 800 ms for a network path update.
//! On macOS, `macos-wifi-tx-rate` enables Wi-Fi transmit rate queries that may
//! perform synchronous IPC through CoreWLAN. The default `macos-sc-bindings`
//! feature enables additional SystemConfiguration bindings. Basic discovery
//! remains available with this feature disabled.
//!
//! ```
//! for interface in netdev::interfaces() {
//!     println!("{}: {:?}", interface.name, interface.ip_addrs_with_prefix());
//! }
//! ```
//!
#![cfg_attr(
    feature = "gateway",
    doc = "[`default_interface`] and [`default_gateway`] return [`DefaultRouteError`] on failure. Both require the `gateway` feature (enabled by default)."
)]
#![cfg_attr(
    not(feature = "gateway"),
    doc = "`default_interface` and `default_gateway` require the `gateway` feature (enabled by default)."
)]
//!
//! On Android, initialize `ndk-context` before discovery or statistics refresh with
//! the default `android-jni` feature. A missing context can abort the process
//! when built with `panic = "abort"`.
//! Standalone binaries can disable default features and enable `gateway` separately.

pub mod interface;
pub mod net;
mod os;
pub mod prelude;
#[cfg(feature = "gateway")]
pub mod route;
pub mod stats;

pub use ipnet;

pub use interface::interface::Interface;
pub use interface::{Interfaces, interfaces, interfaces_into};
pub use net::device::NetworkDevice;
pub use net::mac::MacAddr;

#[cfg(feature = "gateway")]
pub use interface::default_interface;
#[cfg(feature = "gateway")]
pub use route::{DefaultRouteError, default_gateway};

#[cfg(feature = "gateway")]
#[allow(deprecated)]
pub use interface::get_default_interface;
#[allow(deprecated)]
pub use interface::get_interfaces;
#[cfg(feature = "gateway")]
#[allow(deprecated)]
pub use route::get_default_gateway;
