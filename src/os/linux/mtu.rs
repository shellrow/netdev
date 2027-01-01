use libc::{AF_INET, SIOCGIFMTU, SOCK_DGRAM, ifreq, ioctl, socket};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

pub(crate) fn get_mtu(name: &str) -> Option<u32> {
    // SAFETY: A zeroed ifreq is valid for SIOCGIFMTU and terminates the name.
    let mut request: ifreq = unsafe { std::mem::zeroed() };
    if name.len() >= request.ifr_name.len() || name.as_bytes().contains(&0) {
        return None;
    }
    for (slot, byte) in request.ifr_name.iter_mut().zip(name.bytes()) {
        *slot = byte as libc::c_char;
    }

    // SAFETY: This socket call takes only integer arguments.
    let fd = unsafe { socket(AF_INET, SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
    if fd < 0 {
        return None;
    }
    // SAFETY: socket returned a new descriptor and ownership transfers exactly once.
    let socket = unsafe { OwnedFd::from_raw_fd(fd) };
    // SAFETY: The descriptor is live and the request is writable for the entire call.
    if unsafe { ioctl(socket.as_raw_fd(), SIOCGIFMTU as _, &mut request) } < 0 {
        return None;
    }
    // SAFETY: A successful SIOCGIFMTU initializes the MTU member of the union.
    Some(unsafe { request.ifr_ifru.ifru_mtu } as u32)
}
