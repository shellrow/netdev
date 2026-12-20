[crates-badge]: https://img.shields.io/crates/v/netdev.svg
[crates-url]: https://crates.io/crates/netdev
[license-badge]: https://img.shields.io/crates/l/netdev.svg
[examples-url]: https://github.com/shellrow/netdev/tree/main/examples
[doc-url]: https://docs.rs/netdev/latest/netdev
[doc-interface-url]: https://docs.rs/netdev/latest/netdev/interface/interface/struct.Interface.html
[netdev-github-url]: https://github.com/shellrow/netdev
[default-net-github-url]: https://github.com/shellrow/default-net
[default-net-crates-io-url]: https://crates.io/crates/default-net

# netdev [![Crates.io][crates-badge]][crates-url] ![License][license-badge]

Cross-platform library for enumerating network interfaces with metadata.    
`netdev` provides a unified API for discovering local network interfaces
and retrieving commonly used metadata across platforms.

## Key Features
- Enumerate all available network interfaces
- Detect the default network interface
- Retrieve interface metadata:
  - Interface type
  - MAC address
  - IPv4 / IPv6 addresses and prefixes
  - MTU, flags, operational state, etc...
- Native traffic statistics (RX/TX bytes) when available
- Designed for **cross-platform**

See the [Interface][doc-interface-url] struct documentation for more details.

## Supported platforms
- Linux
- macOS
- Windows
- Android
- iOS and tvOS
- FreeBSD, NetBSD, and OpenBSD
- illumos

## Usage
The 1.0 development branch requires Rust 1.88 or later. For tvOS, use Rust
1.95 or later with the prebuilt `aarch64-apple-tvos` target.

Add `netdev` to your `Cargo.toml`:
```toml
[dependencies]
netdev = "0.48"
```

On the 1.0 development branch, use `netdev::interfaces()` to iterate over a
snapshot or `netdev::interfaces_into(&mut rows)` to reuse a vector. Both finish
discovery before returning. The 0.x `get_interfaces()` function still returns
a vector and is deprecated in 1.0.

## Cargo features

| Feature | Default | Effect | Deprecated alias |
| --- | --- | --- | --- |
| `gateway` | Yes | Default-interface and gateway lookups, gateway addresses, and DNS servers. | — |
| `android-jni` | Yes | Android traffic, DHCP, and Wi-Fi metadata, plus DNS with `gateway`. | `android-extra` |
| `macos-sc-bindings` | Yes | Additional SystemConfiguration bindings. Basic discovery works without them. | `apple-system-configuration-extra` |
| `macos-wifi-tx-rate` | No | Wi-Fi transmit rate via CoreWLAN. May perform synchronous IPC. | `apple-wifi-extra` |
| `serde` | No | Serialization and deserialization of interface data. | — |

For netdev 0.48, use the original names in the alias column for platform features.
These names remain supported throughout 1.x.

For more details, see [examples][examples-url] or [doc][doc-url]. 

## Platform notes

Interface discovery and default-route lookups are synchronous.

- **Linux** uses routing information to avoid more-specific routes. A split VPN
  can affect the fallback probe.
- **Windows** may send ARP requests when `gateway` is enabled.
- **Android** apps using `android-jni` must initialize `ndk-context` before the
  first interface or counter lookup. Without it, `panic = "abort"` terminates the process.
  Some metadata requires `ACCESS_NETWORK_STATE` or `ACCESS_WIFI_STATE`.
  Standalone binaries can disable default features and enable `gateway` as needed.
- **macOS** Xcode targets may need to link `SystemConfiguration.framework`.
  Byte counters wrap at 4 GiB on macOS, iOS, and tvOS.
- **iOS and tvOS** may wait up to 800 ms for a network path update.
- **illumos** supports default-interface lookup but lacks traffic counters,
  gateway addresses, and DNS servers.

## Project History
This crate was originally published as [default-net][default-net-crates-io-url]
and was later rebranded to `netdev` by the author for future expansion, clearer naming, and long-term maintenance.
