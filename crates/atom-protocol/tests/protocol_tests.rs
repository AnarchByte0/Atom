use atom_protocol::*;

#[test]
fn header_video_and_audio_roundtrip() {
    let vhdr = PacketHeader {
        version: PROTOCOL_VERSION,
        packet_type: PacketType::Video,
        flags: flags::MARKER,
        sender_id: 42,
        seq: 1337,
        media_meta: MediaMeta::Video(VideoMeta {
            stream_type: StreamType::VideoHead,
            codec: VideoCodecId::Av1,
            spatial_layer: SpatialLayer::Mid,
            temporal_layer: TemporalLayer::Fps15,
            is_keyframe: true,
            frame_id: 99,
            frag_idx: 2,
            frag_cnt: 5,
        }),
    };
    let encoded = vhdr.encode();
    assert_eq!(encoded.len(), HEADER_LEN);
    assert_eq!(PacketHeader::decode(&encoded).unwrap(), vhdr);

    let ahdr = PacketHeader {
        version: PROTOCOL_VERSION,
        packet_type: PacketType::Audio,
        flags: flags::DRED_PRESENT,
        sender_id: 7,
        seq: 99999,
        media_meta: MediaMeta::Audio(AudioMeta {
            codec: 0,
            mode: AudioMode::Shout,
            vad_active: true,
            timestamp_delta: 0x05_4321,
        }),
    };
    assert_eq!(PacketHeader::decode(&ahdr.encode()).unwrap(), ahdr);
}

#[test]
fn aead_seal_open_and_tamper_rejection() {
    let key = generate_key();
    let cipher = MediaCipher::new(&key, 1);
    let hdr = PacketHeader {
        version: PROTOCOL_VERSION,
        packet_type: PacketType::Audio,
        flags: 0,
        sender_id: 12,
        seq: 5,
        media_meta: MediaMeta::Audio(AudioMeta {
            codec: 0,
            mode: AudioMode::Normal,
            vad_active: true,
            timestamp_delta: 960,
        }),
    };
    let payload = b"hello encrypted voice";
    let mut pkt = PacketEnvelope::seal(&cipher, Direction::Media, &hdr, 5, payload).unwrap();

    let (dec_hdr, nonce, pt) = PacketEnvelope::open(&cipher, Direction::Media, &pkt).unwrap();
    assert_eq!(dec_hdr, hdr);
    assert_eq!(nonce, 5);
    assert_eq!(pt, payload);

    // Tamper AAD (spatial/mode byte in header)
    pkt[9] ^= 0x01;
    assert!(matches!(
        PacketEnvelope::open(&cipher, Direction::Media, &pkt),
        Err(ProtocolError::AuthFailed)
    ));
    pkt[9] ^= 0x01;

    // Tamper auth tag
    let last = pkt.len() - 1;
    pkt[last] ^= 0xFF;
    assert!(matches!(
        PacketEnvelope::open(&cipher, Direction::Media, &pkt),
        Err(ProtocolError::AuthFailed)
    ));
}

#[test]
fn replay_window_handles_reorder_duplicates_and_old() {
    let mut w = ReplayWindow::new();
    assert!(w.check_and_update(100).is_ok());
    assert!(w.check_and_update(100).is_err()); // duplicate
    assert!(w.check_and_update(99).is_ok()); // out-of-order within window
    assert!(w.check_and_update(99).is_err()); // duplicate out-of-order
    assert!(w.check_and_update(37).is_ok()); // behind=63 (exact boundary)
    assert!(w.check_and_update(36).is_err()); // behind=64 (too old)
    assert!(w.check_and_update(200).is_ok()); // jump > 64
    assert!(w.check_and_update(136).is_err()); // now too old
    assert!(w.check_and_update(137).is_ok()); // valid boundary
}

#[test]
fn coalesced_batch_roundtrip() {
    let key1 = generate_key();
    let key2 = generate_key();
    let c1 = MediaCipher::new(&key1, 0);
    let c2 = MediaCipher::new(&key2, 0);

    let h1 = PacketHeader {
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
    let h2 = PacketHeader {
        sender_id: 2,
        seq: 10,
        ..h1
    };

    let p1 = PacketEnvelope::seal(&c1, Direction::Media, &h1, 1, b"voice-from-1").unwrap();
    let p2 = PacketEnvelope::seal(&c2, Direction::Media, &h2, 10, b"voice-from-2").unwrap();

    let datagrams = CoalescedBatch::pack(&[p1.clone(), p2.clone()]);
    assert_eq!(datagrams.len(), 1);
    let unpacked = CoalescedBatch::unpack(&datagrams[0]).unwrap();
    assert_eq!(unpacked.len(), 2);
    assert_eq!(unpacked[0], p1.as_slice());
    assert_eq!(unpacked[1], p2.as_slice());
}

#[test]
fn control_packets_roundtrip() {
    let fb = Feedback {
        rtt_est_ms: 42,
        loss_permille: 15,
        jitter_us: 3200,
        delay_gradient_us: -120,
        rx_budget_kbps: 1500,
    };
    assert_eq!(Feedback::decode(&fb.encode()).unwrap(), fb);

    let vis = VisibilityUpdate {
        entries: vec![
            VisibilityEntry {
                player_id: 3,
                screen_px: 140,
                occlusion: 10,
                flags: 0,
                distance_mm: 12_500,
                max_audio_dist_mm: 80_000,
            },
            VisibilityEntry {
                player_id: 9,
                screen_px: 0,
                occlusion: 255,
                flags: VisibilityEntry::FLAG_HIDDEN_BY_USER,
                distance_mm: 0,
                max_audio_dist_mm: 0,
            },
        ],
    };
    assert_eq!(VisibilityUpdate::decode(&vis.encode()).unwrap(), vis);

    // Legacy 6-byte entries (pre-distance) still decode, with distance fields zeroed.
    let legacy: Vec<u8> = vec![1, 0, 3, 0, 140, 10, 0];
    let decoded = VisibilityUpdate::decode(&legacy).unwrap();
    assert_eq!(decoded.entries.len(), 1);
    assert_eq!(decoded.entries[0].player_id, 3);
    assert_eq!(decoded.entries[0].distance_mm, 0);
    assert_eq!(decoded.entries[0].max_audio_dist_mm, 0);

    let ctrl = StreamControl {
        opcode: StreamControlOpcode::SetCodec,
        target_player_id: 5,
        param: VideoCodecId::Av1 as u32,
    };
    assert_eq!(StreamControl::decode(&ctrl.encode()).unwrap(), ctrl);
}
