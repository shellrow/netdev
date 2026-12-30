# Migrating to netdev 1.0

If you use netdev 0.48, you can upgrade in stages. The deprecated functions
keep their signatures throughout 1.x, and the old Cargo feature names remain
valid aliases. If your build denies warnings, update deprecated imports and
calls when you change the dependency.

For older releases, see [Earlier 0.x versions](#earlier-0x-versions).

## Update the dependency

netdev 1.0 requires Rust 1.88 or later. The prebuilt `aarch64-apple-tvos`
target requires Rust 1.95 or later.

Update `Cargo.toml`, keeping any existing `features` and `default-features` settings.

```toml
[dependencies]
netdev = "1"
```

If your library exposes netdev types, coordinate the upgrade with downstream
users. Rust treats `netdev::Interface` from 0.48 and 1.x as distinct types.
Run `cargo tree -d` to check for multiple versions.

### MAC addresses

netdev 1.0 re-exports `MacAddr` from `mac-addr` 0.4. netdev 0.48 uses 0.3.
If you exchange MAC addresses with netdev, import `netdev::MacAddr` or update
your direct or workspace dependency to `mac-addr = "0.4"`. The two versions
define distinct types. If you need both, convert a 0.3 address with
`netdev::MacAddr::from_octets(old.octets())`.

For fixed-width text, use `MacAddr::try_from_hex_format` to distinguish invalid
input from a valid all-zero address. `MacAddr::from_hex_format` now returns
the all-zero address for any malformed input.

## Replace deprecated calls

The prelude keeps its 0.48 exports. Import the new functions explicitly or
use qualified paths such as `netdev::interfaces()`.

| Deprecated in 1.0 | Replacement | Replacement return type |
| --- | --- | --- |
| `get_interfaces()` | `netdev::interfaces()` | `Interfaces` |
| `get_default_interface()` or `Interface::default()` | `netdev::default_interface()` | `Result<Interface, DefaultRouteError>` |
| `get_default_gateway()` | `netdev::default_gateway()` | `Result<NetworkDevice, DefaultRouteError>` |
| `netdev::net::ip::get_local_ipaddr()` | `netdev::net::ip::local_ip_addr()` | `Option<IpAddr>` |

### Iterate over interfaces

Replace `get_interfaces().into_iter()` with `interfaces()`. The iterator
yields owned `Interface` values. Call `find`, `filter` or `next_back` directly.

```rust
fn main() {
    for row in netdev::interfaces().filter(|row| row.is_up()) {
        println!("{}", row.name);
    }
}
```

Each call completes discovery before returning, even with `find` or `take(1)`.
`len()` counts remaining items. Order can vary between snapshots.

### Keep a vector when you need one

For indexing, sorting, serialization or borrowed access, collect once with
`let rows: Vec<_> = netdev::interfaces().collect();`. Use `rows.iter().find(...)`
for a borrowed match. If a callback expects `fn() -> Vec<Interface>`, wrap
the collection in a function.

```rust
use netdev::Interface;

fn snapshot() -> Vec<Interface> {
    netdev::interfaces().collect()
}

fn main() {
    let list: fn() -> Vec<Interface> = snapshot;
    let rows = list();
    if let Some(row) = rows.iter().find(|row| row.is_up()) {
        println!("{}", row.name);
    }
}
```

For repeated samples, call `netdev::interfaces_into(&mut rows)`. It drops
the previous entries and reuses the vector's allocation if the new entries
fit. An empty or failed discovery clears the vector. Individual fields can
still allocate. Use `rows.retain(|row| row.is_up())` to filter in place.

### Handle default-route errors

Route lookups require the `gateway` feature, enabled by default.
`default_interface()` and `default_gateway()` return `DefaultRouteError`
on failure. The enum is non-exhaustive, so keep a fallback arm.

```rust
use netdev::DefaultRouteError;

fn main() -> Result<(), DefaultRouteError> {
    match netdev::default_gateway() {
        Ok(device) => println!("{device:?}"),
        Err(DefaultRouteError::GatewayUnavailable) => println!("Gateway unknown"),
        Err(other) => return Err(other),
    }
    Ok(())
}
```

`GatewayUnavailable` means an interface was selected but its gateway is
unknown. `SelectionUnavailable` means selection failed without a fallback
source address. `NoMatchingInterface` means the fallback address matched
no interface.

If your caller returns `Result<_, String>`, use
`netdev::default_interface().map_err(|err| err.to_string())?`.
The display text can differ from the original strings, which the deprecated
functions preserve.

## Rename Cargo features

Default capabilities are unchanged. Cargo now enables the new feature names
by default. The old names still work when enabled explicitly.
You can update explicit feature lists, workspace dependencies, forwarded
features and CI commands independently.

| 0.48 alias | Preferred in 1.x | Default |
| --- | --- | --- |
| `android-extra` | `android-jni` | Yes |
| `apple-system-configuration-extra` | `macos-sc-bindings` | Yes |
| `apple-wifi-extra` | `macos-wifi-tx-rate` | No |

`gateway` and `serde` keep their names. For standalone Android binaries
without an initialized `ndk-context`, disable default features and enable
`gateway` separately if needed. Use `cargo tree -e features -i netdev` to
check whether another dependency enables `android-jni`. See the
[platform notes](README.md#platform-notes) for runtime requirements.

## Check behavior and stored data

- **Route selection.** Interface indices can be zero, repeated or reused.
  An exact source address match takes priority over a subnet match. With
  duplicate indices, netdev now keeps the matched entry. This can change
  default marking and DNS assignment. Ambiguous indices can leave gateway
  information unavailable.
- **Source addresses.** A fallback can select an interface whose `default`
  flag is false. The fixed UDP probe in `local_ip_addr()` can follow a
  different route, particularly on Linux.
- **iOS and tvOS.** netdev now uses gateways from Network.framework only
  when the path has a single non-loopback interface that matches the selected
  interface. If no other gateway is known, `default_gateway()` can return
  `GatewayUnavailable`. Link-local IPv6 gateways with and without an embedded
  scope ID now appear once on the matching interface.
- **macOS sandboxes.** As in 0.48.2, if both configuration reads fail and
  either is denied, netdev skips the SystemConfiguration fallback to avoid
  a crash. Display names, type information and DHCP settings may be missing.
- **Linux DHCP.** When systemd leaves the DHCP status unknown and matching
  NetworkManager profiles disagree, netdev now returns `None` for the
  affected IP version.
- **Interface types on Apple platforms, BSD and illumos.** Check stored
  `InterfaceType::value()` codes for `BasicIsdn`, `Isdn`, `AsymmetricDsl`,
  `RateAdaptDsl`, `SymmetricDsl`, `VeryHighSpeedDsl`, `IPOverAtm` and `Bridge`.
- **Windows interface types.** The unmapped value `u32::MAX` now decodes to
  `InterfaceType::Unknown`, whose `value()` is `1`.
- **Diagnostics.** Failed MTU lookups on Linux and Android and connector
  lookups on Windows no longer print to stderr. Check `Interface::mtu` for
  `None` and `is_connector_present()` for `false`.
- **JSON.** The 0.48 format is preserved with matching features. Keep the
  same `gateway` setting for readers and writers. Readers without it discard
  `gateway`, `dns_servers` and `default`. Readers with it require
  `dns_servers` and `default`.

## Earlier 0.x versions

If you prefer a staged upgrade, update to 0.48.2 first.

- **0.30** — Import `Interface`, `NetworkDevice` and `MacAddr` from the crate
  root and `InterfaceType` from `netdev::interface::types`. Review address
  constructors when switching to `netdev::ipnet`.
- **0.40** — Check exhaustive matches for `InterfaceType::Wwan` and update
  literals and stored data for `ipv6_addr_flags`, `auto_negotiate`,
  `dhcp_v4_enabled` and `dhcp_v6_enabled`.

Keep the old reader until you have tested conversion. Preserve host addresses,
prefix lengths and the alignment of IPv6 addresses with their scope IDs and flags.
