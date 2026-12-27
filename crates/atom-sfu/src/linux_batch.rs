//! High-throughput batch UDP helpers (`sendmmsg` / `recvmmsg` + `SO_REUSEPORT`).
//! On Linux these issue real kernel batch syscalls over `AsRawFd`; on Windows/macOS
//! and other targets they fall back cleanly to non-blocking `tokio::net::UdpSocket`.

use std::net::SocketAddr;
use tokio::net::UdpSocket;

/// Enables `SO_REUSEPORT` on Unix sockets so multiple SFU workers can share a UDP port.
#[cfg(unix)]
pub fn configure_reuse_port(sock: &socket2::Socket) -> std::io::Result<()> {
    sock.set_reuse_port(true)
}

#[cfg(not(unix))]
pub fn configure_reuse_port(_sock: &socket2::Socket) -> std::io::Result<()> {
    Ok(())
}

/// Sends up to `packets.len()` UDP datagrams using `sendmmsg` on Linux (chunked at 64 per syscall).
/// Returns the number of datagrams successfully submitted to the kernel.
#[cfg(target_os = "linux")]
pub fn send_batch(sock: &UdpSocket, packets: &[(SocketAddr, Vec<u8>)]) -> usize {
    use std::os::fd::AsRawFd;

    const MAX_CHUNK: usize = 64;
    let fd = sock.as_raw_fd();
    let mut total_sent = 0usize;

    for chunk in packets.chunks(MAX_CHUNK) {
        let count = chunk.len();
        let mut addrs: Vec<(libc::sockaddr_storage, libc::socklen_t)> = Vec::with_capacity(count);
        let mut iovecs: Vec<libc::iovec> = Vec::with_capacity(count);
        let mut msgs: Vec<libc::mmsghdr> = Vec::with_capacity(count);

        for (addr, payload) in chunk {
            addrs.push(sockaddr_to_storage(*addr));
            iovecs.push(libc::iovec {
                iov_base: payload.as_ptr() as *mut libc::c_void,
                iov_len: payload.len(),
            });
        }

        for i in 0..count {
            let (storage, addr_len) = &mut addrs[i];
            let mut hdr: libc::msghdr = unsafe { std::mem::zeroed() };
            hdr.msg_name = storage as *mut _ as *mut libc::c_void;
            hdr.msg_namelen = *addr_len;
            hdr.msg_iov = &mut iovecs[i];
            hdr.msg_iovlen = 1;
            msgs.push(libc::mmsghdr {
                msg_hdr: hdr,
                msg_len: 0,
            });
        }

        let rc = unsafe { libc::sendmmsg(fd, msgs.as_mut_ptr(), count as _, libc::MSG_DONTWAIT as _) };
        if rc > 0 {
            total_sent += rc as usize;
        }
    }

    total_sent
}

/// Sends up to `packets.len()` UDP datagrams using `sendmmsg` on Linux (chunked at 64 per syscall).
/// Falls back to async `send_to` on Windows/macOS so IOCP readiness never drops packets.
pub async fn send_batch_async(sock: &UdpSocket, packets: &[(SocketAddr, Vec<u8>)]) -> usize {
    #[cfg(target_os = "linux")]
    {
        send_batch(sock, packets)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let mut sent = 0usize;
        for (addr, payload) in packets {
            if sock.send_to(payload, *addr).await.is_ok() {
                sent += 1;
            }
        }
        sent
    }
}

/// Sends the same borrowed `payload` to multiple `targets` using `sendmmsg` on Linux
/// (chunked at 64 per syscall with zero payload cloning).
#[cfg(target_os = "linux")]
pub async fn send_same_payload_batch_async(
    sock: &UdpSocket,
    payload: &[u8],
    targets: &[SocketAddr],
) -> usize {
    use std::os::fd::AsRawFd;

    const MAX_CHUNK: usize = 64;
    let fd = sock.as_raw_fd();
    let mut total_sent = 0usize;

    for chunk in targets.chunks(MAX_CHUNK) {
        let count = chunk.len();
        let mut addrs: Vec<(libc::sockaddr_storage, libc::socklen_t)> = Vec::with_capacity(count);
        let mut iov = libc::iovec {
            iov_base: payload.as_ptr() as *mut libc::c_void,
            iov_len: payload.len(),
        };
        let mut msgs: Vec<libc::mmsghdr> = Vec::with_capacity(count);

        for addr in chunk {
            addrs.push(sockaddr_to_storage(*addr));
        }

        for (storage, addr_len) in &mut addrs {
            let mut hdr: libc::msghdr = unsafe { std::mem::zeroed() };
            hdr.msg_name = storage as *mut _ as *mut libc::c_void;
            hdr.msg_namelen = *addr_len;
            hdr.msg_iov = &mut iov;
            hdr.msg_iovlen = 1;
            msgs.push(libc::mmsghdr {
                msg_hdr: hdr,
                msg_len: 0,
            });
        }

        let rc = unsafe { libc::sendmmsg(fd, msgs.as_mut_ptr(), count as _, libc::MSG_DONTWAIT as _) };
        if rc > 0 {
            total_sent += rc as usize;
        }
    }

    total_sent
}

/// Non-Linux fallback for `send_same_payload_batch_async` using async `send_to`.
#[cfg(not(target_os = "linux"))]
pub async fn send_same_payload_batch_async(
    sock: &UdpSocket,
    payload: &[u8],
    targets: &[SocketAddr],
) -> usize {
    let mut sent = 0usize;
    for addr in targets {
        if sock.send_to(payload, *addr).await.is_ok() {
            sent += 1;
        }
    }
    sent
}

/// Non-Linux fallback for `send_batch` using non-blocking `try_send_to`.
#[cfg(not(target_os = "linux"))]
pub fn send_batch(sock: &UdpSocket, packets: &[(SocketAddr, Vec<u8>)]) -> usize {
    let mut sent = 0usize;
    for (addr, payload) in packets {
        if sock.try_send_to(payload, *addr).is_ok() {
            sent += 1;
        }
    }
    sent
}

/// Receives up to `max_packets` UDP datagrams using `recvmmsg` with `MSG_DONTWAIT` on Linux.
#[cfg(target_os = "linux")]
pub fn recv_batch(sock: &UdpSocket, max_packets: usize, max_payload: usize) -> Vec<(SocketAddr, Vec<u8>)> {
    use std::os::fd::AsRawFd;

    let count = max_packets.clamp(1, 64);
    let fd = sock.as_raw_fd();
    let mut bufs: Vec<Vec<u8>> = (0..count).map(|_| vec![0u8; max_payload]).collect();
    let mut addrs: Vec<libc::sockaddr_storage> = (0..count).map(|_| unsafe { std::mem::zeroed() }).collect();
    let mut iovecs: Vec<libc::iovec> = Vec::with_capacity(count);
    let mut msgs: Vec<libc::mmsghdr> = Vec::with_capacity(count);

    for i in 0..count {
        iovecs.push(libc::iovec {
            iov_base: bufs[i].as_mut_ptr() as *mut libc::c_void,
            iov_len: bufs[i].len(),
        });
    }

    for i in 0..count {
        let mut hdr: libc::msghdr = unsafe { std::mem::zeroed() };
        hdr.msg_name = &mut addrs[i] as *mut _ as *mut libc::c_void;
        hdr.msg_namelen = std::mem::size_of::<libc::sockaddr_storage>() as libc::socklen_t;
        hdr.msg_iov = &mut iovecs[i];
        hdr.msg_iovlen = 1;
        msgs.push(libc::mmsghdr {
            msg_hdr: hdr,
            msg_len: 0,
        });
    }

    let rc = unsafe {
        libc::recvmmsg(
            fd,
            msgs.as_mut_ptr(),
            count as _,
            libc::MSG_DONTWAIT as _,
            std::ptr::null_mut(),
        )
    };

    if rc <= 0 {
        return Vec::new();
    }

    let n = rc as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let len = (msgs[i].msg_len as usize).min(bufs[i].len());
        if let Some(addr) = storage_to_sockaddr(&addrs[i]) {
            let mut payload = std::mem::take(&mut bufs[i]);
            payload.truncate(len);
            out.push((addr, payload));
        }
    }
    out
}

/// Non-Linux fallback for `recv_batch` using non-blocking `try_recv_from`.
#[cfg(not(target_os = "linux"))]
pub fn recv_batch(sock: &UdpSocket, max_packets: usize, max_payload: usize) -> Vec<(SocketAddr, Vec<u8>)> {
    let mut out = Vec::new();
    let mut tmp = vec![0u8; max_payload];
    for _ in 0..max_packets {
        match sock.try_recv_from(&mut tmp) {
            Ok((len, addr)) => out.push((addr, tmp[..len].to_vec())),
            Err(_) => break,
        }
    }
    out
}

#[cfg(target_os = "linux")]
fn sockaddr_to_storage(addr: SocketAddr) -> (libc::sockaddr_storage, libc::socklen_t) {
    let mut storage: libc::sockaddr_storage = unsafe { std::mem::zeroed() };
    match addr {
        SocketAddr::V4(v4) => {
            let sa = libc::sockaddr_in {
                sin_family: libc::AF_INET as libc::sa_family_t,
                sin_port: v4.port().to_be(),
                sin_addr: libc::in_addr {
                    s_addr: u32::from_ne_bytes(v4.ip().octets()),
                },
                sin_zero: [0; 8],
            };
            unsafe {
                std::ptr::write(&mut storage as *mut _ as *mut libc::sockaddr_in, sa);
            }
            (storage, std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t)
        }
        SocketAddr::V6(v6) => {
            let sa = libc::sockaddr_in6 {
                sin6_family: libc::AF_INET6 as libc::sa_family_t,
                sin6_port: v6.port().to_be(),
                sin6_flowinfo: v6.flowinfo(),
                sin6_addr: libc::in6_addr {
                    s6_addr: v6.ip().octets(),
                },
                sin6_scope_id: v6.scope_id(),
            };
            unsafe {
                std::ptr::write(&mut storage as *mut _ as *mut libc::sockaddr_in6, sa);
            }
            (storage, std::mem::size_of::<libc::sockaddr_in6>() as libc::socklen_t)
        }
    }
}

#[cfg(target_os = "linux")]
fn storage_to_sockaddr(storage: &libc::sockaddr_storage) -> Option<SocketAddr> {
    use std::net::{Ipv4Addr, Ipv6Addr, SocketAddrV4, SocketAddrV6};

    match storage.ss_family as libc::c_int {
        libc::AF_INET => {
            let sa = unsafe { *(storage as *const _ as *const libc::sockaddr_in) };
            let ip = Ipv4Addr::from(sa.sin_addr.s_addr.to_ne_bytes());
            let port = u16::from_be(sa.sin_port);
            Some(SocketAddr::V4(SocketAddrV4::new(ip, port)))
        }
        libc::AF_INET6 => {
            let sa = unsafe { *(storage as *const _ as *const libc::sockaddr_in6) };
            let ip = Ipv6Addr::from(sa.sin6_addr.s6_addr);
            let port = u16::from_be(sa.sin6_port);
            Some(SocketAddr::V6(SocketAddrV6::new(ip, port, sa.sin6_flowinfo, sa.sin6_scope_id)))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn send_and_recv_batch_roundtrip() {
        let tx = UdpSocket::bind("127.0.0.1:0").await.expect("bind tx");
        let rx = UdpSocket::bind("127.0.0.1:0").await.expect("bind rx");
        let rx_addr = rx.local_addr().expect("rx addr");

        let packets = vec![
            (rx_addr, b"atom-batch-1".to_vec()),
            (rx_addr, b"atom-batch-2".to_vec()),
            (rx_addr, b"atom-batch-3".to_vec()),
        ];

        let sent = send_batch_async(&tx, &packets).await;
        assert_eq!(sent, packets.len());

        // Wait for loopback delivery then drain with recv_batch.
        let mut received = Vec::new();
        for _ in 0..20 {
            received.extend(recv_batch(&rx, 16, 1500));
            if received.len() == 3 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        assert_eq!(received.len(), 3);
        let payloads: Vec<&[u8]> = received.iter().map(|(_, p)| p.as_slice()).collect();
        assert!(payloads.contains(&b"atom-batch-1".as_slice()));
        assert!(payloads.contains(&b"atom-batch-2".as_slice()));
        assert!(payloads.contains(&b"atom-batch-3".as_slice()));
    }
}
