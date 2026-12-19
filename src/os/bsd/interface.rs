#[cfg(feature = "gateway")]
use crate::os::unix::route::{attach_gateways, mark_default};
use crate::{interface::interface::Interface, os::unix::interface::unix_interfaces};

pub fn interfaces() -> Vec<Interface> {
    #[cfg(not(feature = "gateway"))]
    {
        unix_interfaces()
    }
    #[cfg(feature = "gateway")]
    {
        use crate::os::unix::dns::get_system_dns_conf;

        let mut ifaces: Vec<Interface> = unix_interfaces();

        attach_gateways(
            &mut ifaces,
            super::route::get_gateway_map(),
            std::convert::identity,
        );
        mark_default(
            &mut ifaces,
            crate::net::ip::get_local_ipaddr(),
            None,
            get_system_dns_conf,
        );
        ifaces
    }
}
