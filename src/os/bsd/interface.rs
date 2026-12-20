#[cfg(feature = "gateway")]
use crate::os::unix::route::{attach_gateways, mark_default};
use crate::{interface::interface::Interface, os::unix::interface::unix_interfaces};

pub(crate) fn fill_interfaces(ifaces: &mut Vec<Interface>) {
    unix_interfaces(ifaces);

    #[cfg(feature = "gateway")]
    {
        use crate::os::unix::dns::get_system_dns_conf;

        attach_gateways(
            ifaces,
            super::route::get_gateway_map(),
            std::convert::identity,
        );
        mark_default(
            ifaces,
            crate::net::ip::local_ip_addr(),
            None,
            get_system_dns_conf,
        );
    }
}
