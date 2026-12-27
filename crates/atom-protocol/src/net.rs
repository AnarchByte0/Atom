//! UDP socket tuning shared by the SFU and all clients.
//!
//! OS defaults for `SO_RCVBUF` are small (64 KiB on Windows); under bursty
//! fan-out (coalesced audio batches, video keyframes) the kernel silently
//! drops datagrams, which shows up as voice stutter and packet loss far
//! before any application-level limit. All media sockets are bound through
//! this helper so every deployment gets the same, generous buffers.

use std::io;
use std::net::{SocketAddr, UdpSocket};

/// Default receive buffer: survives ~3200 coalesced voice datagrams.
pub const DEFAULT_RECV_BUF: usize = 4 << 20;
/// Default send buffer: enough for a full flush tick of fan-out to many viewers.
pub const DEFAULT_SEND_BUF: usize = 1 << 20;

/// Binds a UDP socket on `addr` with enlarged kernel buffers.
/// Buffer sizes are best-effort: values above the OS maximum are clamped
/// by the kernel, and failure to set them never fails the bind.
pub fn bind_udp(addr: SocketAddr, recv_buf: usize, send_buf: usize) -> io::Result<UdpSocket> {
    let domain = if addr.is_ipv4() {
        socket2::Domain::IPV4
    } else {
        socket2::Domain::IPV6
    };
    let sock = socket2::Socket::new(domain, socket2::Type::DGRAM, Some(socket2::Protocol::UDP))?;
    #[cfg(unix)]
    let _ = sock.set_reuse_port(true);
    sock.bind(&addr.into())?;
    let _ = sock.set_recv_buffer_size(recv_buf);
    let _ = sock.set_send_buffer_size(send_buf);
    Ok(sock.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bind_udp_tunes_buffers_without_failing() {
        let sock = bind_udp("127.0.0.1:0".parse().unwrap(), DEFAULT_RECV_BUF, DEFAULT_SEND_BUF).unwrap();
        let local = sock.local_addr().unwrap();
        assert!(local.port() > 0);
    }
}
