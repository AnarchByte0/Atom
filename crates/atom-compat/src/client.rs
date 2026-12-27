use crate::plasmo::{PlasmoCompatBackend, PlasmoSessionConfig};
use crate::svc::{SvcCompatBackend, SvcSessionConfig};
use crate::{BackendKind, CompatError, IncomingVoice, OutgoingVoice, TransportBackend};
use rtrb::{Consumer, RingBuffer};
use std::io;
use std::net::{ToSocketAddrs, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

/// Live non-blocking UDP client wrapping `SvcCompatBackend` (AES-128-GCM)
/// or `PlasmoCompatBackend` (AES-128-GCM) so Atom clients can connect to existing
/// SVC 2.6.x / Plasmo Voice v2 servers without installing those mods.
pub struct CompatUdpClient {
    socket: UdpSocket,
    backend: Box<dyn TransportBackend>,
    svc_auth_backend: Option<SvcCompatBackend>,
    seq: u64,
    rx_consumer: Consumer<IncomingVoice>,
    authenticated: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
    rx_thread: Option<thread::JoinHandle<()>>,
}

impl CompatUdpClient {
    pub fn connect(
        kind: BackendKind,
        host: &str,
        port: u16,
        player_uuid: [u8; 16],
        secret_uuid: [u8; 16],
    ) -> io::Result<Self> {
        let host = if host.trim().is_empty() {
            "127.0.0.1"
        } else {
            host.trim()
        };
        let addrs: Vec<std::net::SocketAddr> = (host, port).to_socket_addrs()?.collect();
        let addr = addrs
            .iter()
            .copied()
            .find(|a| a.is_ipv4())
            .or_else(|| addrs.first().copied())
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no resolved address"))?;

        let bind_addr = if addr.is_ipv6() {
            "[::]:0"
        } else {
            "0.0.0.0:0"
        };
        let socket = UdpSocket::bind(bind_addr)?;
        socket.connect(addr)?;
        let rx_sock = socket.try_clone()?;
        let _ = rx_sock.set_read_timeout(Some(Duration::from_millis(50)));

        let tx_backend = make_backend(kind, player_uuid, secret_uuid);
        let svc_auth_backend = (kind == BackendKind::SvcCompat).then(|| {
            SvcCompatBackend::new(SvcSessionConfig {
                player_uuid,
                secret_uuid,
            })
        });

        // Immediately send SVC Authenticate packet upon UDP connect (fresh AES-GCM nonce)
        if let Some(ref ab) = svc_auth_backend
            && let Ok(auth) = ab.encode_authenticate()
        {
            let _ = socket.send(&auth);
        }

        let (mut rx_prod, rx_consumer) = RingBuffer::<IncomingVoice>::new(128);
        let running = Arc::new(AtomicBool::new(true));
        let authenticated = Arc::new(AtomicBool::new(kind != BackendKind::SvcCompat));
        let rx_run = running.clone();
        let rx_auth = authenticated.clone();

        let rx_thread = thread::spawn(move || {
            let mut buf = [0u8; 2048];
            let mut svc_rx = (kind == BackendKind::SvcCompat).then(|| {
                SvcCompatBackend::new(SvcSessionConfig {
                    player_uuid,
                    secret_uuid,
                })
            });
            let mut pv_rx = (kind == BackendKind::PlasmoCompat).then(|| {
                PlasmoCompatBackend::new(PlasmoSessionConfig {
                    player_uuid,
                    secret_uuid,
                })
            });
            let mut rx_voice_logs: u32 = 0;
            let mut rx_err_logs: u32 = 0;
            while rx_run.load(Ordering::Relaxed) {
                let Ok(n) = rx_sock.recv(&mut buf) else {
                    continue;
                };
                if let Some(ref mut s) = svc_rx {
                    match s.decode_packet(&buf[..n]) {
                        Ok(opt) => {
                            if s.needs_connection_check {
                                s.needs_connection_check = false;
                                if let Ok(cc) = s.encode_connection_check() {
                                    let _ = rx_sock.send(&cc);
                                }
                            }
                            if s.authenticated {
                                rx_auth.store(true, Ordering::Relaxed);
                            }
                            if let Some(voice) = opt {
                                if rx_voice_logs < 5 {
                                    rx_voice_logs += 1;
                                    eprintln!(
                                        "[Atom][SVC-RX] voice pkt len={} seq={} dist={:?} whisper={}",
                                        voice.opus_payload.len(),
                                        voice.sequence,
                                        voice.distance,
                                        voice.whispering
                                    );
                                }
                                let _ = rx_prod.push(voice);
                            }
                        }
                        Err(e) => {
                            if rx_err_logs < 10 {
                                rx_err_logs += 1;
                                eprintln!(
                                    "[Atom][SVC-RX] decode error ({n}B, head={:02x?}): {e:?}",
                                    &buf[..n.min(4)]
                                );
                            }
                        }
                    }
                } else if let Some(ref mut p) = pv_rx {
                    match p.decode_packet(&buf[..n]) {
                        Ok(Some(voice)) => {
                            if rx_voice_logs < 5 {
                                rx_voice_logs += 1;
                                eprintln!(
                                    "[Atom][PV-RX] voice pkt len={} seq={}",
                                    voice.opus_payload.len(),
                                    voice.sequence
                                );
                            }
                            let _ = rx_prod.push(voice);
                        }
                        Ok(None) => {}
                        Err(e) => {
                            if rx_err_logs < 10 {
                                rx_err_logs += 1;
                                eprintln!(
                                    "[Atom][PV-RX] decode error ({n}B, head={:02x?}): {e:?}",
                                    &buf[..n.min(4)]
                                );
                            }
                        }
                    }
                }
            }
        });

        Ok(Self {
            socket,
            backend: tx_backend,
            svc_auth_backend,
            seq: 1,
            rx_consumer,
            authenticated,
            running,
            rx_thread: Some(rx_thread),
        })
    }

    pub fn kind(&self) -> BackendKind {
        self.backend.kind()
    }

    pub fn is_authenticated(&self) -> bool {
        self.authenticated.load(Ordering::Relaxed)
    }

    pub fn send_keepalive(&mut self) -> Result<(), CompatError> {
        if !self.is_authenticated()
            && let Some(ref ab) = self.svc_auth_backend
            && let Ok(auth) = ab.encode_authenticate()
        {
            let _ = self.socket.send(&auth);
        }
        let pkt = self.backend.encode_keepalive()?;
        let _ = self.socket.send(&pkt);
        Ok(())
    }

    pub fn send_audio(&mut self, whispering: bool, opus_payload: &[u8]) -> Result<(), CompatError> {
        let seq = self.seq;
        self.seq = self.seq.wrapping_add(1);
        let frame = OutgoingVoice {
            sequence: seq,
            whispering,
            opus_payload: opus_payload.to_vec(),
        };
        let pkt = self.backend.encode_audio(&frame)?;
        let _ = self.socket.send(&pkt);
        Ok(())
    }

    pub fn poll_audio(&mut self) -> Option<IncomingVoice> {
        self.rx_consumer.pop().ok()
    }
}

impl Drop for CompatUdpClient {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(t) = self.rx_thread.take() {
            let _ = t.join();
        }
    }
}

fn make_backend(
    kind: BackendKind,
    player_uuid: [u8; 16],
    secret_uuid: [u8; 16],
) -> Box<dyn TransportBackend> {
    match kind {
        BackendKind::PlasmoCompat => Box::new(PlasmoCompatBackend::new(PlasmoSessionConfig {
            player_uuid,
            secret_uuid,
        })),
        BackendKind::SvcCompat | BackendKind::Atom => {
            Box::new(SvcCompatBackend::new(SvcSessionConfig {
                player_uuid,
                secret_uuid,
            }))
        }
    }
}
