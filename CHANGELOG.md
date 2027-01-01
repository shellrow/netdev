# Changelog

## 1.0.0

Changes since 0.48.2. See the [migration guide](MIGRATION.md) for examples
and replacement APIs.

### Added

- `interfaces()` captures a snapshot and returns an `Interfaces` iterator
  that yields owned `Interface` values.
- `interfaces_into()` reuses a caller-provided vector across snapshots.
- `default_interface()` and `default_gateway()` return `DefaultRouteError`
  on failure. Both require the `gateway` feature, enabled by default.
- With `gateway` enabled, `net::ip::local_ip_addr()` returns the source
  address the OS selects for a fixed UDP probe.

### Changed

- netdev requires Rust 1.88 or later. The prebuilt `aarch64-apple-tvos`
  target requires Rust 1.95 or later.
- netdev now re-exports `MacAddr` from `mac-addr` 0.4. Rust treats the 0.3
  and 0.4 versions as distinct types.
- Renamed the `*-extra` Cargo features to `android-jni`, `macos-sc-bindings`
  and `macos-wifi-tx-rate`. Default capabilities are unchanged.
- netdev no longer prints to stderr when MTU lookups fail on Linux or
  Android, or when connector lookups fail on Windows.

### Deprecated

- `get_interfaces()`, `get_default_interface()`, `Interface::default()`,
  `get_default_gateway()` and `net::ip::get_local_ipaddr()` retain their
  original signatures throughout 1.x.
- The old `*-extra` feature names remain available as aliases throughout 1.x.

### Fixed

- Default route selection now keeps the interface that matched the source
  address even when multiple interfaces share an index.
- On iOS and tvOS, netdev uses gateways from Network.framework only when
  the path identifies a single matching interface. Link-local IPv6 gateways
  reported with and without an embedded scope ID now appear only once.
- On Linux, when systemd leaves DHCP status unknown and matching NetworkManager
  profiles disagree, netdev reports `None` for the affected IP version.
- On Linux and Android, netdev validates interface names before reading
  sysfs or querying traffic counters.
- Corrected numeric `InterfaceType` mappings on Apple platforms, BSD and
  illumos. On Windows, `u32::MAX` now decodes to `InterfaceType::Unknown`.
