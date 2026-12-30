use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct DhcpState {
    pub v4: Option<bool>,
    pub v6: Option<bool>,
}

/// Read profiles at most once per enumeration, only if systemd leaves gaps.
#[derive(Default)]
pub(super) struct DhcpLookup {
    profiles: Option<HashMap<String, ProfileMethods>>,
}

impl DhcpLookup {
    pub(super) fn get(&mut self, iface_name: &str, ifindex: u32) -> DhcpState {
        let mut state = systemd_networkd_dhcp_state(ifindex);
        if state.v4.is_none() {
            state.v4 = systemd_ipv4_lease(ifindex);
        }
        self.fill_from_profiles(iface_name, state)
    }

    fn fill_from_profiles(&mut self, iface_name: &str, mut state: DhcpState) -> DhcpState {
        if state.v4.is_some() && state.v6.is_some() {
            return state;
        }
        let profiles = self.profiles.get_or_insert_with(network_manager_profiles);
        if let Some(methods) = profiles.get(iface_name) {
            state.v4 = state.v4.or(methods.v4.value());
            state.v6 = state.v6.or(methods.v6.value());
        }
        state
    }
}

fn systemd_networkd_dhcp_state(ifindex: u32) -> DhcpState {
    if ifindex == 0 {
        return DhcpState::default();
    }
    let path = PathBuf::from(format!("/run/systemd/netif/links/{ifindex}"));
    let Ok(content) = fs::read_to_string(path) else {
        return DhcpState::default();
    };
    parse_systemd_networkd_link(&content)
}

fn systemd_ipv4_lease(ifindex: u32) -> Option<bool> {
    if ifindex == 0 {
        return None;
    }
    let path = PathBuf::from(format!("/run/systemd/netif/leases/{ifindex}"));
    fs::read_to_string(path).is_ok().then_some(true)
}

#[derive(Default)]
struct ProfileMethods {
    v4: Agreement,
    v6: Agreement,
}

// A later profile cannot resolve a disagreement between earlier profiles.
#[derive(Default)]
enum Agreement {
    #[default]
    Unset,
    Known(bool),
    Conflict,
}

impl Agreement {
    fn record(&mut self, value: Option<bool>) {
        let Some(value) = value else { return };
        match *self {
            Self::Unset => *self = Self::Known(value),
            Self::Known(previous) if previous != value => *self = Self::Conflict,
            _ => {}
        }
    }

    fn value(&self) -> Option<bool> {
        match *self {
            Self::Known(value) => Some(value),
            Self::Unset | Self::Conflict => None,
        }
    }
}

fn network_manager_profiles() -> HashMap<String, ProfileMethods> {
    let mut profiles = HashMap::new();
    for dir in [
        "/run/NetworkManager/system-connections",
        "/etc/NetworkManager/system-connections",
    ] {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if !entry.file_type().is_ok_and(|kind| kind.is_file()) {
                continue;
            }
            if let Ok(content) = fs::read_to_string(entry.path()) {
                record_network_manager_connection(&mut profiles, &content);
            }
        }
    }
    profiles
}

fn parse_systemd_networkd_link(content: &str) -> DhcpState {
    let mut inferred = DhcpState::default();
    let mut explicit = DhcpState::default();

    for line in content.lines() {
        let Some((key, value)) = split_key_value(line) else {
            continue;
        };
        if key.starts_with("DHCP4_CLIENT_") {
            inferred.v4 = Some(true);
            continue;
        }
        if key.starts_with("DHCP6_CLIENT_") {
            inferred.v6 = Some(true);
            continue;
        }
        if key == "DHCP" {
            explicit = parse_systemd_dhcp_value(value);
        }
    }

    let mut result = inferred;
    if explicit.v4.is_some() {
        result.v4 = explicit.v4;
    }
    if explicit.v6.is_some() {
        result.v6 = explicit.v6;
    }
    result
}

fn parse_systemd_dhcp_value(value: &str) -> DhcpState {
    match value.trim().to_ascii_lowercase().as_str() {
        "yes" | "true" | "both" => DhcpState {
            v4: Some(true),
            v6: Some(true),
        },
        "ipv4" => DhcpState {
            v4: Some(true),
            v6: Some(false),
        },
        "ipv6" => DhcpState {
            v4: Some(false),
            v6: Some(true),
        },
        "no" | "false" | "none" => DhcpState {
            v4: Some(false),
            v6: Some(false),
        },
        _ => DhcpState::default(),
    }
}

fn record_network_manager_connection(
    profiles: &mut HashMap<String, ProfileMethods>,
    content: &str,
) {
    let mut section = "";
    let mut iface_name = "";
    let mut v4 = None;
    let mut v6 = None;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            section = name.trim();
            continue;
        }
        let Some((key, value)) = split_key_value(line) else {
            continue;
        };
        match (section, key) {
            ("connection", "interface-name") => iface_name = value,
            ("ipv4", "method") => v4 = parse_network_manager_ipv4_method(value),
            ("ipv6", "method") => v6 = parse_network_manager_ipv6_method(value),
            _ => {}
        }
    }

    if iface_name.is_empty() || (v4.is_none() && v6.is_none()) {
        return;
    }

    let methods = profiles.entry(iface_name.to_owned()).or_default();
    methods.v4.record(v4);
    methods.v6.record(v6);
}

fn parse_network_manager_ipv4_method(method: &str) -> Option<bool> {
    match method.trim().to_ascii_lowercase().as_str() {
        "auto" => Some(true),
        "manual" | "disabled" | "link-local" | "shared" => Some(false),
        _ => None,
    }
}

fn parse_network_manager_ipv6_method(method: &str) -> Option<bool> {
    match method.trim().to_ascii_lowercase().as_str() {
        "dhcp" => Some(true),
        "manual" | "disabled" | "link-local" => Some(false),
        _ => None,
    }
}

fn split_key_value(line: &str) -> Option<(&str, &str)> {
    let (key, value) = line.split_once('=')?;
    Some((key.trim(), value.trim()))
}

#[cfg(test)]
mod tests {
    use super::{
        DhcpLookup, DhcpState, parse_network_manager_ipv4_method,
        parse_network_manager_ipv6_method, parse_systemd_networkd_link,
        record_network_manager_connection,
    };

    fn lookup_with_profiles(contents: &[&str]) -> DhcpLookup {
        let mut profiles = Default::default();
        for content in contents {
            record_network_manager_connection(&mut profiles, content);
        }
        DhcpLookup {
            profiles: Some(profiles),
        }
    }

    #[test]
    fn parses_systemd_networkd_dhcp_values() {
        assert_eq!(
            parse_systemd_networkd_link("ADMIN_STATE=configured\nDHCP=yes\n"),
            DhcpState {
                v4: Some(true),
                v6: Some(true),
            }
        );
        assert_eq!(
            parse_systemd_networkd_link("DHCP=ipv4\n"),
            DhcpState {
                v4: Some(true),
                v6: Some(false),
            }
        );
        assert_eq!(
            parse_systemd_networkd_link("DHCP=ipv6\n"),
            DhcpState {
                v4: Some(false),
                v6: Some(true),
            }
        );
    }

    #[test]
    fn detects_systemd_runtime_client_keys() {
        assert_eq!(
            parse_systemd_networkd_link("DHCP4_CLIENT_ADDRESS=192.0.2.10\n"),
            DhcpState {
                v4: Some(true),
                v6: None,
            }
        );
        assert_eq!(
            parse_systemd_networkd_link("DHCP6_CLIENT_DUID=00:01:00:01\n"),
            DhcpState {
                v4: None,
                v6: Some(true),
            }
        );
    }

    #[test]
    fn explicit_systemd_dhcp_value_overrides_runtime_keys() {
        assert_eq!(
            parse_systemd_networkd_link("DHCP4_CLIENT_ADDRESS=192.0.2.10\nDHCP=no\n"),
            DhcpState {
                v4: Some(false),
                v6: Some(false),
            }
        );
    }

    #[test]
    fn parses_network_manager_connection_for_matching_interface() {
        let content = "\
[connection]
id=Wired
interface-name=eth0

[ipv4]
method=auto

[ipv6]
method=dhcp
";
        let mut lookup = lookup_with_profiles(&[content]);
        assert_eq!(
            lookup.get("eth0", 0),
            DhcpState {
                v4: Some(true),
                v6: Some(true),
            }
        );
        assert_eq!(lookup.get("wlan0", 0), DhcpState::default());
    }

    #[test]
    fn conflicting_profiles_leave_only_the_disputed_family_unknown() {
        let auto = "[connection]\ninterface-name=eth0\n[ipv4]\nmethod=auto\n[ipv6]\nmethod=dhcp";
        let manual =
            "[connection]\ninterface-name=eth0\n[ipv4]\nmethod=manual\n[ipv6]\nmethod=dhcp";
        for profiles in [[auto, manual], [manual, auto]] {
            let mut lookup = lookup_with_profiles(&profiles);
            assert_eq!(
                lookup.get("eth0", 0),
                DhcpState {
                    v4: None,
                    v6: Some(true),
                }
            );
        }

        let disabled = "[connection]\ninterface-name=eth0\n[ipv6]\nmethod=disabled";
        let mut lookup = lookup_with_profiles(&[auto, disabled, auto]);
        assert_eq!(
            lookup.get("eth0", 0),
            DhcpState {
                v4: Some(true),
                v6: None,
            }
        );
    }

    #[test]
    fn profiles_fill_missing_families_without_overriding_systemd() {
        let v4 = "[connection]\ninterface-name=eth0\n[ipv4]\nmethod=auto\n[ipv6]\nmethod=auto";
        let v6 = "[connection]\ninterface-name=eth0\n[ipv6]\nmethod=manual";
        let other = "[connection]\ninterface-name=eth1\n[ipv4]\nmethod=manual";
        let mut lookup = lookup_with_profiles(&[v4, v6, other]);
        assert_eq!(
            lookup.get("eth0", 0),
            DhcpState {
                v4: Some(true),
                v6: Some(false),
            }
        );
        assert_eq!(lookup.get("eth1", 0).v4, Some(false));

        let systemd = parse_systemd_networkd_link("DHCP6_CLIENT_DUID=00:01");
        assert_eq!(
            lookup.fill_from_profiles("eth0", systemd),
            DhcpState {
                v4: Some(true),
                v6: Some(true),
            }
        );
    }

    #[test]
    fn complete_systemd_state_skips_profile_loading() {
        let mut lookup = DhcpLookup::default();
        let state = parse_systemd_networkd_link("DHCP=ipv6");
        assert_eq!(lookup.fill_from_profiles("eth0", state), state);
        assert!(lookup.profiles.is_none());
    }

    #[test]
    fn parses_network_manager_ipv4_methods() {
        assert_eq!(parse_network_manager_ipv4_method("auto"), Some(true));
        assert_eq!(parse_network_manager_ipv4_method("manual"), Some(false));
        assert_eq!(parse_network_manager_ipv4_method("disabled"), Some(false));
        assert_eq!(parse_network_manager_ipv4_method("unknown"), None);
    }

    #[test]
    fn parses_network_manager_ipv6_methods() {
        assert_eq!(parse_network_manager_ipv6_method("dhcp"), Some(true));
        assert_eq!(parse_network_manager_ipv6_method("auto"), None);
        assert_eq!(parse_network_manager_ipv6_method("manual"), Some(false));
        assert_eq!(parse_network_manager_ipv6_method("disabled"), Some(false));
        assert_eq!(parse_network_manager_ipv6_method("link-local"), Some(false));
    }
}
