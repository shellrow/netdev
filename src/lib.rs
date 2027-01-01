//! Discover network interfaces and inspect their addresses, link properties and traffic counters.
//!
//! [`interfaces`] captures a snapshot and yields owned [`Interface`] values.
//! Discovery is synchronous and best effort. An empty snapshot can mean
//! discovery failed. Metadata availability depends on the OS, driver and permissions.
//!
//! ```
//! for interface in netdev::interfaces() {
//!     println!("{}: {:?}", interface.name, interface.ip_addrs_with_prefix());
//! }
//! ```
//!
//! To migrate from [`get_interfaces`], use `interfaces().collect::<Vec<_>>()`
//! when you need a vector, or [`interfaces_into`] to reuse one across calls.
//!
//! # Default routes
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
//! Each lookup takes a fresh snapshot. A selected interface can lack gateway
//! information. To inspect both at the same time, use the selected interface's
//! `gateway` field.
//!
//! # Features and platform limits
//!
//! - `serde` enables serialization of interface data. Keep `gateway` consistent
//!   between readers and writers because it changes the fields on [`Interface`].
//! - On Android, initialize `ndk-context` before discovery or statistics refresh
//!   with the default `android-jni` feature. A missing context can abort the
//!   process with `panic = "abort"`. If the panic unwinds, netdev skips JNI
//!   queries for the rest of the process. Keep the context alive until all
//!   calls finish. Standalone binaries can disable defaults and enable
//!   `gateway` separately.
//! - On macOS, `macos-wifi-tx-rate` enables synchronous Wi-Fi transmit rate
//!   queries through CoreWLAN. The default `macos-sc-bindings` feature enables
//!   additional SystemConfiguration bindings. Basic discovery works without it.
//!   A sandbox may prevent netdev from reading display names and DHCP settings.
//! - On iOS and tvOS, discovery can wait up to 800 ms for a network path update.
//! - On Windows, `gateway` can cause ARP requests during discovery.
//! - On illumos, traffic counters, gateway addresses and DNS servers are unavailable.

/// Interface discovery, addresses and link properties.
pub mod interface;
/// Network devices, IP addresses and MAC addresses.
pub mod net;
mod os;
pub mod prelude;
#[cfg(feature = "gateway")]
/// Default gateway lookup and errors shared by default route queries.
pub mod route;
/// Per-interface traffic statistics.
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
