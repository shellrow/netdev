#[cfg(target_family = "unix")]
pub mod unix;

#[cfg(any(target_os = "linux", target_os = "android"))]
pub mod linux;

#[cfg(target_os = "android")]
pub mod android;

#[cfg(target_vendor = "apple")]
pub mod darwin;

#[cfg(target_os = "macos")]
pub mod macos;

#[cfg(any(target_os = "ios", target_os = "tvos"))]
pub mod ios;

#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(any(target_os = "openbsd", target_os = "freebsd", target_os = "netbsd"))]
pub mod bsd;

#[cfg(target_os = "illumos")]
pub mod illumos;

#[cfg(all(test, any(target_os = "linux", windows)))]
mod tests {
    #[test]
    fn optional_lookup_failures_are_quiet() {
        // Isolate stderr from other tests and disable libtest's output capture.
        const CHILD: &str = "NETDEV_TEST_OPTIONAL_LOOKUP";
        if std::env::var_os(CHILD).is_some() {
            #[cfg(target_os = "linux")]
            {
                use super::linux::mtu::get_mtu;
                assert_eq!(get_mtu("bad\0name"), None);
                assert_eq!(get_mtu(&"x".repeat(libc::IFNAMSIZ)), None);
                assert_eq!(get_mtu("invalid/name"), None);
            }
            #[cfg(windows)]
            assert!(!super::windows::flags::is_connector_present(0));
            return;
        }
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "os::tests::optional_lookup_failures_are_quiet",
                "--nocapture",
            ])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
        assert!(
            output.stderr.is_empty(),
            "{:?}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
