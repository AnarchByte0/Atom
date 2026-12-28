use atom_compat::plasmo::{PlasmoCompatBackend, PlasmoSessionConfig};
use atom_compat::svc::{SVC_MAGIC, SvcCompatBackend, SvcPacketType, SvcSessionConfig, write_varint};
use atom_compat::{BackendKind, OutgoingVoice, TransportBackend};

#[test]
fn svc_compat_audio_and_keepalive_roundtrip() {
    let mut svc = SvcCompatBackend::new(SvcSessionConfig {
        player_uuid: [1u8; 16],
        secret_uuid: [2u8; 16],
    });
    assert_eq!(svc.kind(), BackendKind::SvcCompat);

    let out = OutgoingVoice {
        sequence: 42,
        whispering: true,
        opus_payload: vec![0xAA, 0xBB, 0xCC],
    };
    let wire = svc.encode_audio(&out).unwrap();
    assert_eq!(wire[0], SVC_MAGIC);
    let decoded = svc.decode_packet(&wire).unwrap().unwrap();
    assert_eq!(decoded.sequence, 42);
    assert!(decoded.whispering);
    assert_eq!(decoded.opus_payload, vec![0xAA, 0xBB, 0xCC]);

    // Server-to-client AES-128-GCM PlayerSound packet
    let mut plain = vec![SvcPacketType::PlayerSound as u8];
    plain.extend_from_slice(&[5u8; 16]); // channelId
    plain.extend_from_slice(&[7u8; 16]); // senderUuid
    write_varint(2, &mut plain);
    plain.extend_from_slice(&[0x11, 0x22]);
    plain.extend_from_slice(&99i64.to_be_bytes());
    plain.extend_from_slice(&12.5f32.to_be_bytes());
    plain.push(0); // flags

    let s2c = svc.encrypt_s2c_for_test(&plain);
    let rx = svc.decode_packet(&s2c).unwrap().unwrap();
    assert_eq!(rx.sender_uuid, [7u8; 16]);
    assert_eq!(rx.sequence, 99);
    assert_eq!(rx.distance, Some(12.5));
    assert_eq!(rx.opus_payload, vec![0x11, 0x22]);

    let ka = svc.encode_keepalive().unwrap();
    assert!(svc.decode_packet(&ka).unwrap().is_none());
    assert!(svc.decode_packet(&[0x00, 0x01]).is_err());
}

#[test]
fn plasmo_compat_audio_and_keepalive_roundtrip() {
    let mut pv = PlasmoCompatBackend::new(PlasmoSessionConfig {
        player_uuid: [3u8; 16],
        secret_uuid: [4u8; 16],
    });
    assert_eq!(pv.kind(), BackendKind::PlasmoCompat);

    let out = OutgoingVoice {
        sequence: 77,
        whispering: false,
        opus_payload: vec![1, 2, 3, 4],
    };
    let wire = pv.encode_audio(&out).unwrap();
    let decoded = pv.decode_packet(&wire).unwrap().unwrap();
    assert_eq!(decoded.sequence, 77);
    assert_eq!(decoded.opus_payload, vec![1, 2, 3, 4]);

    let ka = pv.encode_keepalive().unwrap();
    assert!(pv.decode_packet(&ka).unwrap().is_none());
    assert!(pv.decode_packet(&[0x99, 0x02]).is_err());
}

#[test]
fn compat_udp_client_svc_loopback() {
    let server = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    server
        .set_read_timeout(Some(std::time::Duration::from_secs(1)))
        .unwrap();
    let port = server.local_addr().unwrap().port();

    let mut client = atom_compat::CompatUdpClient::connect(
        BackendKind::SvcCompat,
        "127.0.0.1",
        port,
        [1u8; 16],
        [2u8; 16],
    )
    .unwrap();

    // First packet from client is SVC Authenticate
    let mut buf = [0u8; 256];
    let (n, src) = server.recv_from(&mut buf).unwrap();
    assert!(n > 17 && buf[0] == SVC_MAGIC);

    // Server replies with AuthenticateAck
    let srv_cipher = SvcCompatBackend::new(SvcSessionConfig {
        player_uuid: [1u8; 16],
        secret_uuid: [2u8; 16],
    });
    server
        .send_to(
            &srv_cipher.encrypt_s2c_for_test(&[SvcPacketType::AuthenticateAck as u8]),
            src,
        )
        .unwrap();

    // Receive ConnectionCheck from client, reply ConnectionCheckAck
    let (n2, _) = server.recv_from(&mut buf).unwrap();
    assert!(n2 > 17 && buf[0] == SVC_MAGIC);
    server
        .send_to(
            &srv_cipher.encrypt_s2c_for_test(&[SvcPacketType::ConnectionCheckAck as u8]),
            src,
        )
        .unwrap();

    client.send_audio(false, &[0xDE, 0xAD, 0xBE, 0xEF]).unwrap();
    let (n3, _) = server.recv_from(&mut buf).unwrap();
    assert!(n3 > 17 && buf[0] == SVC_MAGIC);

    // Reply with an encrypted PlayerSound packet
    let mut plain = vec![SvcPacketType::PlayerSound as u8];
    plain.extend_from_slice(&[8u8; 16]); // channelId
    plain.extend_from_slice(&[9u8; 16]); // senderUuid
    write_varint(2, &mut plain);
    plain.extend_from_slice(&[0xCA, 0xFE]);
    plain.extend_from_slice(&1i64.to_be_bytes());
    plain.extend_from_slice(&4.0f32.to_be_bytes());
    plain.push(0);
    server
        .send_to(&srv_cipher.encrypt_s2c_for_test(&plain), src)
        .unwrap();

    let mut got = None;
    for _ in 0..30 {
        if let Some(v) = client.poll_audio() {
            got = Some(v);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let v = got.expect("expected PlayerSound frame");
    assert_eq!(v.sender_uuid, [9u8; 16]);
    assert_eq!(v.opus_payload, vec![0xCA, 0xFE]);
    assert!(client.is_authenticated());
}

#[test]
fn compat_udp_client_plasmo_v2_live_loopback() {
    use atom_compat::plasmo::{PLASMO_MAGIC, PlasmoTcpHandshake};

    let server = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    server
        .set_read_timeout(Some(std::time::Duration::from_secs(1)))
        .unwrap();
    let port = server.local_addr().unwrap().port();

    let cfg = PlasmoSessionConfig {
        player_uuid: [0x11; 16],
        secret_uuid: [0x22; 16],
    };
    let handshake_bytes = PlasmoTcpHandshake::encode_udp_secret_response(port, &cfg);
    let (decoded_port, decoded_cfg) =
        PlasmoTcpHandshake::decode_udp_secret_response(&handshake_bytes).unwrap();
    assert_eq!(decoded_port, port);

    let mut client = atom_compat::CompatUdpClient::connect(
        BackendKind::PlasmoCompat,
        "127.0.0.1",
        decoded_port,
        decoded_cfg.player_uuid,
        decoded_cfg.secret_uuid,
    )
    .unwrap();

    let mut srv_backend = PlasmoCompatBackend::new(cfg);

    // 1) Keepalive Ping from client -> server decrypts cleanly
    client.send_keepalive().unwrap();
    let mut buf = [0u8; 512];
    let (n1, src) = server.recv_from(&mut buf).unwrap();
    assert!(n1 > 16);
    assert_eq!(u32::from_be_bytes(buf[..4].try_into().unwrap()), PLASMO_MAGIC);
    assert!(srv_backend.decode_packet(&buf[..n1]).unwrap().is_none());

    // 2) Audio TX from client -> server decrypts exact Opus payload
    let tx_opus = vec![0x12, 0x34, 0x56, 0x78];
    client.send_audio(false, &tx_opus).unwrap();
    let (n2, _) = server.recv_from(&mut buf).unwrap();
    let rx_on_srv = srv_backend.decode_packet(&buf[..n2]).unwrap().unwrap();
    assert_eq!(rx_on_srv.sender_uuid, [0x11; 16]);
    assert_eq!(rx_on_srv.opus_payload, tx_opus);

    // 3) Audio RX from server -> client polls exact sender + Opus payload
    let mut other_srv = PlasmoCompatBackend::new(PlasmoSessionConfig {
        player_uuid: [0x33; 16],
        secret_uuid: [0x22; 16],
    });
    let rx_opus = vec![0xAB, 0xCD, 0xEF];
    let wire = other_srv
        .encode_audio(&OutgoingVoice {
            sequence: 55,
            whispering: false,
            opus_payload: rx_opus.clone(),
        })
        .unwrap();
    server.send_to(&wire, src).unwrap();

    let mut got = None;
    for _ in 0..30 {
        if let Some(v) = client.poll_audio() {
            got = Some(v);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let v = got.expect("expected Plasmo Voice v2 audio frame");
    assert_eq!(v.sender_uuid, [0x33; 16]);
    assert_eq!(v.sequence, 55);
    assert_eq!(v.opus_payload, rx_opus);
}
