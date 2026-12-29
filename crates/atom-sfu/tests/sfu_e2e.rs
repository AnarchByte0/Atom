use atom_protocol::*;
use atom_sfu::{SfuConfig, SfuServer};
use std::time::Duration;
use tokio::net::UdpSocket;

async fn recv_with_timeout(sock: &UdpSocket, buf: &mut [u8]) -> Option<usize> {
    tokio::time::timeout(Duration::from_millis(500), sock.recv(buf))
        .await
        .ok()?
        .ok()
}

fn make_control_pkt(
    cipher: &MediaCipher,
    sender_id: u16,
    seq: u32,
    pkt_type: PacketType,
    payload: &[u8],
) -> Vec<u8> {
    let hdr = PacketHeader {
        version: PROTOCOL_VERSION,
        packet_type: pkt_type,
        flags: 0,
        sender_id,
        seq,
        media_meta: MediaMeta::Raw(0),
    };
    PacketEnvelope::seal(cipher, Direction::ClientToServer, &hdr, seq as u64, payload).unwrap()
}

#[tokio::test]
async fn sfu_audio_fanout_visibility_and_codec_negotiation() {
    let sfu = SfuServer::bind(SfuConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        coalesce_interval: Duration::from_millis(10),
        ..Default::default()
    })
    .await
    .unwrap();
    let sfu_addr = sfu.local_addr().unwrap();

    let k_media_1 = generate_key();
    let k_ctrl_1 = generate_key();
    let k_ctrl_2 = generate_key();
    let k_ctrl_3 = generate_key();

    // Peer 1: HW AV1 sender; Peer 2: dav1d viewer; Peer 3: legacy H264-only viewer
    let caps_av1_sender = CodecCaps(CodecCaps::AV1_HW_ENC | CodecCaps::H264_SW_ENC);
    let caps_dav1d = CodecCaps(CodecCaps::AV1_DAV1D_DEC | CodecCaps::H264_SW_DEC);
    let caps_legacy = CodecCaps(CodecCaps::H264_SW_DEC);

    sfu.register_peer(1, k_ctrl_1, 0, caps_av1_sender);
    sfu.register_peer(2, k_ctrl_2, 0, caps_dav1d);
    sfu.register_peer(3, k_ctrl_3, 0, caps_legacy);

    let sfu_task = {
        let sfu = sfu.clone();
        tokio::spawn(async move { sfu.run().await })
    };

    let c1 = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let c2 = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let c3 = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    c1.connect(sfu_addr).await.unwrap();
    c2.connect(sfu_addr).await.unwrap();
    c3.connect(sfu_addr).await.unwrap();

    let cc1 = MediaCipher::new(&k_ctrl_1, 0);
    let cc2 = MediaCipher::new(&k_ctrl_2, 0);
    let cc3 = MediaCipher::new(&k_ctrl_3, 0);
    let mc1 = MediaCipher::new(&k_media_1, 0);

    // 1. Bind all NAT addresses with KeepAlive
    c1.send(&make_control_pkt(&cc1, 1, 1, PacketType::KeepAlive, b""))
        .await
        .unwrap();
    c2.send(&make_control_pkt(&cc2, 2, 1, PacketType::KeepAlive, b""))
        .await
        .unwrap();
    c3.send(&make_control_pkt(&cc3, 3, 1, PacketType::KeepAlive, b""))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(20)).await;

    // 2. Test zero-copy Audio fan-out from Peer 1 -> Peer 2
    let audio_hdr = PacketHeader {
        version: PROTOCOL_VERSION,
        packet_type: PacketType::Audio,
        flags: 0,
        sender_id: 1,
        seq: 1,
        media_meta: MediaMeta::Audio(AudioMeta {
            codec: 0,
            mode: AudioMode::Normal,
            vad_active: true,
            timestamp_delta: 20,
        }),
    };
    let audio_pkt =
        PacketEnvelope::seal(&mc1, Direction::Media, &audio_hdr, 1, b"hello-atom-voice").unwrap();
    c1.send(&audio_pkt).await.unwrap();

    let mut buf = [0u8; MAX_UDP_PAYLOAD];
    // The SFU may deliver periodic PauseVideo confirmations (from the step-1
    // keepalives) ahead of the audio packet; skip non-audio datagrams.
    let mut audio_pt = None;
    for _ in 0..6 {
        let Some(n) = recv_with_timeout(&c2, &mut buf).await else {
            break;
        };
        let Ok((_, pkt_type)) = PacketHeader::peek_packet_type(&buf[..n]) else {
            continue;
        };
        if pkt_type != PacketType::Audio {
            continue;
        }
        if let Ok((_, _, pt)) = PacketEnvelope::open(&mc1, Direction::Media, &buf[..n]) {
            audio_pt = Some(pt);
            break;
        }
    }
    assert_eq!(audio_pt.as_deref(), Some(b"hello-atom-voice".as_slice()));

    // 3. Peer 2 sees Peer 1 -> SFU should send SET_CODEC(AV1), RESUME_VIDEO and a
    //    guaranteed REQUEST_KEYFRAME to Peer 1
    let vis2 = VisibilityUpdate {
        entries: vec![VisibilityEntry {
            player_id: 1,
            screen_px: 150,
            occlusion: 0,
            flags: 0,
            distance_mm: 0,
            max_audio_dist_mm: 0,
        }],
    };
    c2.send(&make_control_pkt(
        &cc2,
        2,
        2,
        PacketType::VisibilityUpdate,
        &vis2.encode(),
    ))
    .await
    .unwrap();

    let mut saw_av1 = false;
    let mut saw_resume = false;
    let mut saw_keyframe = false;
    for _ in 0..6 {
        let Some(n) = recv_with_timeout(&c1, &mut buf).await else {
            break;
        };
        let (_, _, pt) = PacketEnvelope::open(&cc1, Direction::ServerToClient, &buf[..n]).unwrap();
        let ctrl = StreamControl::decode(&pt).unwrap();
        if ctrl.opcode == StreamControlOpcode::SetCodec && ctrl.param == VideoCodecId::Av1 as u32 {
            saw_av1 = true;
        }
        if ctrl.opcode == StreamControlOpcode::ResumeVideo {
            saw_resume = true;
        }
        if ctrl.opcode == StreamControlOpcode::RequestKeyframe {
            saw_keyframe = true;
        }
        if saw_av1 && saw_resume && saw_keyframe {
            break;
        }
    }
    assert!(saw_av1, "expected SET_CODEC(AV1) for dav1d-only viewer");
    assert!(saw_resume, "expected RESUME_VIDEO when viewer appears");
    assert!(saw_keyframe, "expected REQUEST_KEYFRAME on (re)activation");

    // 4. Legacy H264-only Peer 3 also looks at Peer 1 -> SFU downgrades Peer 1 to SET_CODEC(H264)
    c3.send(&make_control_pkt(
        &cc3,
        3,
        2,
        PacketType::VisibilityUpdate,
        &vis2.encode(),
    ))
    .await
    .unwrap();

    let n = recv_with_timeout(&c1, &mut buf)
        .await
        .expect("peer 1 should receive SET_CODEC(H264)");
    let (_, _, pt) = PacketEnvelope::open(&cc1, Direction::ServerToClient, &buf[..n]).unwrap();
    let ctrl = StreamControl::decode(&pt).unwrap();
    assert_eq!(ctrl.opcode, StreamControlOpcode::SetCodec);
    assert_eq!(ctrl.param, VideoCodecId::H264 as u32);

    // 5. Video packet from Peer 1 is routed to Peer 2 & Peer 3 (zero-copy)
    let vhdr = PacketHeader {
        version: PROTOCOL_VERSION,
        packet_type: PacketType::Video,
        flags: 0,
        sender_id: 1,
        seq: 1,
        media_meta: MediaMeta::Video(VideoMeta {
            stream_type: StreamType::VideoHead,
            codec: VideoCodecId::H264,
            spatial_layer: SpatialLayer::High,
            temporal_layer: TemporalLayer::Fps15,
            is_keyframe: true,
            frame_id: 1,
            frag_idx: 0,
            frag_cnt: 1,
        }),
    };
    let vpkt = PacketEnvelope::seal(&mc1, Direction::Media, &vhdr, 10, b"video-keyframe").unwrap();
    c1.send(&vpkt).await.unwrap();

    let n = recv_with_timeout(&c2, &mut buf).await.expect("peer 2 should receive video");
    let (_, _, vpt) = PacketEnvelope::open(&mc1, Direction::Media, &buf[..n]).unwrap();
    assert_eq!(vpt, b"video-keyframe");

    sfu.shutdown();
    let _ = sfu_task.await;
}
