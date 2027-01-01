[crates-badge]: https://img.shields.io/crates/v/netdev.svg
[crates-url]: https://crates.io/crates/netdev
[license-badge]: https://img.shields.io/crates/l/netdev.svg
[examples-url]: https://github.com/shellrow/netdev/tree/main/examples
[doc-url]: https://docs.rs/netdev/latest/netdev/

# netdev [![Crates.io][crates-badge]][crates-url] ![License][license-badge]

A cross-platform Rust library for discovering and inspecting network interfaces.

## Key Features

- List local network interfaces
- Find the default interface and gateway
- Read MAC addresses, IPv4 and IPv6 addresses, and network prefixes
- Inspect interface type, MTU, flags, link speed and operational state
- Get DNS server addresses
- Read per-interface traffic counters (RX/TX bytes) when available

## Supported platforms

- Linux
- macOS
- Windows
- Android
- iOS 13.0+ and tvOS 13.0+
- FreeBSD, NetBSD, and OpenBSD
- illumos

## Usage

netdev 1.0 requires Rust 1.88 or later. Add the following dependency to your `Cargo.toml`.

```toml
[dependencies]
netdev = "1"
```

For more details, see the [examples][examples-url] or the [API documentation][doc-url].
Upgrading from 0.x? See the [migration guide](https://github.com/shellrow/netdev/blob/main/MIGRATION.md).

## Cargo features

| Feature | Default | Effect |
| --- | --- | --- |
| `gateway` | Yes | Default interface and gateway lookups, gateway addresses and DNS servers |
| `android-jni` | Yes | Additional Android traffic, DHCP and Wi-Fi data, plus DNS with `gateway` |
| `macos-sc-bindings` | Yes | Additional macOS SystemConfiguration bindings |
| `macos-wifi-tx-rate` | No | Wi-Fi transmit rate via synchronous CoreWLAN queries |
| `serde` | No | Serialization and deserialization of interface data |

## Platform notes

Discovery finishes before `interfaces()` returns. An empty result can also mean
discovery failed. Available metadata depends on the OS, driver and permissions.

- **Linux** considers more-specific routes when selecting the default interface.
- **Windows** may send ARP requests with `gateway` enabled.
- **Android** requires an initialized `ndk-context` when using `android-jni`.
  Without it, discovery or counter refresh can abort the process. Some metadata
  requires `ACCESS_NETWORK_STATE` or `ACCESS_WIFI_STATE`.
- **macOS** apps built with Xcode may need to link `SystemConfiguration.framework`.
  Sandboxed apps may lack display names and DHCP settings.
- **macOS, iOS and tvOS** report 32-bit byte counters that wrap at 4 GiB.
- **iOS and tvOS** may wait up to 800 ms for a network path update.
  The prebuilt `aarch64-apple-tvos` target requires Rust 1.95 or later.
- **illumos** supports default-interface lookup but lacks traffic counters,
  gateway addresses and DNS servers.

## Project history

This crate was originally published as [default-net](https://crates.io/crates/default-net).
