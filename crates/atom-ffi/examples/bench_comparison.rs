use atom_audio::codec::{AudioCodec, OpusVoiceCodec};
use atom_audio::denoiser::{AudioDenoiser, RnNoiseDenoiser};
use atom_audio::dsp::BinauralHrtf;
use atom_compat::plasmo::{PlasmoCompatBackend, PlasmoSessionConfig};
use atom_compat::svc::{SvcCompatBackend, SvcSessionConfig};
use atom_compat::{OutgoingVoice, TransportBackend};
use atom_protocol::{Direction, MediaCipher, PacketEnvelope, PacketHeader, PacketType};
use atom_video::codec::{CompactYuvCodec, OpenH264Codec};
use std::hint::black_box;
use std::time::Instant;

fn make_sine_frame(freq_hz: f32, sample_rate: f32, len: usize) -> Vec<i16> {
    (0..len)
        .map(|i| {
            let t = i as f32 / sample_rate;
            ((2.0 * std::f32::consts::PI * freq_hz * t).sin() * 12_000.0) as i16
        })
        .collect()
}

fn make_test_rgba(w: u32, h: u32, phase: u32) -> Vec<u8> {
    let mut buf = vec![255u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let idx = ((y * w + x) * 4) as usize;
            buf[idx] = ((x + phase * 3) & 0xFF) as u8;
            buf[idx + 1] = ((y * 2 + phase) & 0xFF) as u8;
            buf[idx + 2] = (((x ^ y) + phase * 5) & 0xFF) as u8;
            buf[idx + 3] = 255;
        }
    }
    buf
}

fn main() {
    println!("=== Atom vs SVC 2.6.x vs Plasmo Voice v2 — Release Benchmarks ===");
    println!("Payload baseline: 64-byte Opus voice frame, 50 pkt/s (20 ms/frame @ 48 kHz)\n");

    let opus_payload = vec![0x5Au8; 64];

    // 1. Wire Overhead & AEAD Encryption/Decryption Speed
    const CRYPTO_ITERS: u64 = 100_000;

    let atom_cipher = MediaCipher::new(&[0x42u8; 32], 1);
    let atom_hdr = PacketHeader {
        version: 1,
        packet_type: PacketType::Audio,
        flags: 0,
        sender_id: 7,
        seq: 1,
        media_meta: atom_protocol::MediaMeta::Raw(0),
    };
    let atom_wire = PacketEnvelope::seal(
        &atom_cipher,
        Direction::ClientToServer,
        &atom_hdr,
        1,
        &opus_payload,
    )
    .expect("atom seal");
    let t0 = Instant::now();
    for i in 1..=CRYPTO_ITERS {
        let mut h = atom_hdr;
        h.seq = i as u32;
        let wire = PacketEnvelope::seal(
            &atom_cipher,
            Direction::ClientToServer,
            &h,
            i,
            black_box(&opus_payload),
        )
        .unwrap();
        let opened = PacketEnvelope::open(&atom_cipher, Direction::ClientToServer, &wire).unwrap();
        black_box(opened);
    }
    let atom_crypto_ns = t0.elapsed().as_nanos() as f64 / CRYPTO_ITERS as f64;

    let mut svc = SvcCompatBackend::new(SvcSessionConfig {
        player_uuid: [1u8; 16],
        secret_uuid: [2u8; 16],
    });
    let svc_out = OutgoingVoice {
        sequence: 1,
        whispering: false,
        opus_payload: opus_payload.clone(),
    };
    let svc_wire = svc.encode_audio(&svc_out).expect("svc encode");
    let t1 = Instant::now();
    for i in 1..=CRYPTO_ITERS {
        let msg = OutgoingVoice {
            sequence: i,
            whispering: false,
            opus_payload: opus_payload.clone(),
        };
        let wire = svc.encode_audio(black_box(&msg)).unwrap();
        let dec = svc.decode_packet(&wire).unwrap();
        black_box(dec);
    }
    let svc_crypto_ns = t1.elapsed().as_nanos() as f64 / CRYPTO_ITERS as f64;

    let mut pv = PlasmoCompatBackend::new(PlasmoSessionConfig {
        player_uuid: [3u8; 16],
        secret_uuid: [4u8; 16],
    });
    let pv_out = OutgoingVoice {
        sequence: 1,
        whispering: false,
        opus_payload: opus_payload.clone(),
    };
    let pv_wire = pv.encode_audio(&pv_out).expect("plasmo encode");
    let t2 = Instant::now();
    for i in 1..=CRYPTO_ITERS {
        let msg = OutgoingVoice {
            sequence: i,
            whispering: false,
            opus_payload: opus_payload.clone(),
        };
        let wire = pv.encode_audio(black_box(&msg)).unwrap();
        let dec = pv.decode_packet(&wire).unwrap();
        black_box(dec);
    }
    let pv_crypto_ns = t2.elapsed().as_nanos() as f64 / CRYPTO_ITERS as f64;

    println!("[1] Wire Overhead & Crypto (100,000 encode+decode roundtrips)");
    println!(
        "  Atom (ChaCha20-Poly1305): wire={} B (overhead={} B) | {:.1} ns/pkt | {:.2}M pkt/s",
        atom_wire.len(),
        atom_wire.len() - opus_payload.len(),
        atom_crypto_ns,
        1_000.0 / atom_crypto_ns
    );
    println!(
        "  SVC 2.6.x (AES-128-GCM):  wire={} B (overhead={} B) | {:.1} ns/pkt | {:.2}M pkt/s",
        svc_wire.len(),
        svc_wire.len() - opus_payload.len(),
        svc_crypto_ns,
        1_000.0 / svc_crypto_ns
    );
    println!(
        "  Plasmo v2 compat:         wire={} B (overhead={} B) | {:.1} ns/pkt | {:.2}M pkt/s\n",
        pv_wire.len(),
        pv_wire.len() - opus_payload.len(),
        pv_crypto_ns,
        1_000.0 / pv_crypto_ns
    );

    // 2. Audio Pipeline CPU Cost (20 ms frames @ 48 kHz = 960 samples)
    const AUDIO_FRAMES: usize = 2_000;
    let pcm_frame = make_sine_frame(260.0, 48_000.0, 960);

    let mut opus = OpusVoiceCodec::new();
    let mut enc_buf = Vec::new();
    let mut dec_buf = Vec::new();
    let mut total_opus_bytes = 0usize;
    let ta = Instant::now();
    for _ in 0..AUDIO_FRAMES {
        opus.encode(black_box(&pcm_frame), &mut enc_buf).unwrap();
        total_opus_bytes += enc_buf.len();
        opus.decode(black_box(&enc_buf), &mut dec_buf).unwrap();
        black_box(&dec_buf);
    }
    let opus_us = ta.elapsed().as_secs_f64() * 1_000_000.0 / AUDIO_FRAMES as f64;
    let avg_opus_bytes = total_opus_bytes as f64 / AUDIO_FRAMES as f64;

    let mut rnnoise = RnNoiseDenoiser::new();
    let mut denoised = pcm_frame.clone();
    let tb = Instant::now();
    for _ in 0..AUDIO_FRAMES {
        denoised.copy_from_slice(&pcm_frame);
        let vad = rnnoise.process_pcm16(black_box(&mut denoised));
        black_box(vad);
    }
    let rnnoise_us = tb.elapsed().as_secs_f64() * 1_000_000.0 / AUDIO_FRAMES as f64;

    let mut hrtf = BinauralHrtf::new(48_000);
    let tc = Instant::now();
    for f in 0..AUDIO_FRAMES {
        let az = (f as f32 * 0.05).sin();
        for &s in &pcm_frame {
            let out = hrtf.process_sample(black_box(s as f32 / 32768.0), az, 0.5);
            black_box(out);
        }
    }
    let hrtf_us = tc.elapsed().as_secs_f64() * 1_000_000.0 / AUDIO_FRAMES as f64;

    println!("[2] Audio Pipeline CPU Cost (20 ms real-time budget @ 48 kHz)");
    println!(
        "  Opus encode+decode:   {:.1} us/frame ({:.2}% of 20ms) | avg={:.1} B/frame ({:.1} kbps raw)",
        opus_us,
        opus_us / 200.0,
        avg_opus_bytes,
        avg_opus_bytes * 50.0 * 8.0 / 1000.0
    );
    println!(
        "  RNNoise AI + VAD:     {:.1} us/20ms  ({:.2}% of 20ms)",
        rnnoise_us,
        rnnoise_us / 200.0
    );
    println!(
        "  BinauralHrtf (1 spk): {:.1} us/20ms  ({:.3}% of 20ms)",
        hrtf_us,
        hrtf_us / 200.0
    );
    println!(
        "  BinauralHrtf (10 spk):{:.1} us/20ms  ({:.2}% of 20ms)",
        hrtf_us * 10.0,
        hrtf_us * 10.0 / 200.0
    );
    println!(
        "  BinauralHrtf (50 spk):{:.1} us/20ms  ({:.2}% of 20ms)\n",
        hrtf_us * 50.0,
        hrtf_us * 50.0 / 200.0
    );

    // 3. Video Pipeline (192x144, Atom-only)
    const VID_W: u32 = 192;
    const VID_H: u32 = 144;
    const H264_FRAMES: usize = 120;
    let mut h264 = OpenH264Codec::new();
    let mut h264_bytes = 0usize;
    let tv0 = Instant::now();
    for i in 0..H264_FRAMES {
        let rgba = make_test_rgba(VID_W, VID_H, i as u32);
        if let Some(enc) = h264.encode_rgba(VID_W, VID_H, black_box(&rgba)) {
            h264_bytes += enc.len();
            let dec = h264.decode_to_rgba(black_box(&enc));
            black_box(dec);
        }
    }
    let h264_ms = tv0.elapsed().as_secs_f64() * 1_000.0 / H264_FRAMES as f64;
    let avg_h264_bytes = h264_bytes as f64 / H264_FRAMES as f64;

    const YUV_FRAMES: usize = 200;
    let mut cyuv = CompactYuvCodec::new();
    let mut cyuv_bytes = 0usize;
    let tv1 = Instant::now();
    for i in 0..YUV_FRAMES {
        let rgba = make_test_rgba(VID_W, VID_H, i as u32);
        if let Some(enc) = cyuv.encode_rgba(VID_W, VID_H, black_box(&rgba)) {
            cyuv_bytes += enc.len();
            let dec = CompactYuvCodec::decode_to_rgba(black_box(&enc));
            black_box(dec);
        }
    }
    let cyuv_us = tv1.elapsed().as_secs_f64() * 1_000_000.0 / YUV_FRAMES as f64;
    let avg_cyuv_bytes = cyuv_bytes as f64 / YUV_FRAMES as f64;

    println!("[3] Video Pipeline (192x144 @ 15 FPS, Atom exclusive)");
    println!(
        "  H.264 enc+dec:        {:.2} ms/frame | avg={:.0} B/frame | {:.1} kbps @ 15 FPS",
        h264_ms,
        avg_h264_bytes,
        avg_h264_bytes * 15.0 * 8.0 / 1000.0
    );
    println!(
        "  CompactYUV fallback:  {:.1} us/frame | avg={:.0} B/frame | {:.1} kbps @ 15 FPS",
        cyuv_us,
        avg_cyuv_bytes,
        avg_cyuv_bytes * 15.0 * 8.0 / 1000.0
    );
    println!("  PAUSE_VIDEO idle:     0.00 ms/frame | 0 B/frame | 0.0 kbps\n");

    // 4. Bandwidth Comparison (50 pkt/s audio, UDP+IPv4 header = 28 B excluded)
    let kbps = |bytes: usize, active_players: usize| -> f64 {
        (bytes as f64 * 50.0 * 8.0 / 1000.0) * active_players as f64
    };
    println!("[4] Audio Wire Bandwidth (50 pkt/s, 64 B Opus payload, excl. IP/UDP headers)");
    println!(
        "  Atom Native:  {:.1} kbps/spk | 10 active={:.1} kbps | 50 active={:.1} kbps",
        kbps(atom_wire.len(), 1),
        kbps(atom_wire.len(), 10),
        kbps(atom_wire.len(), 50)
    );
    println!(
        "  SVC 2.6.x:    {:.1} kbps/spk | 10 active={:.1} kbps | 50 active={:.1} kbps",
        kbps(svc_wire.len(), 1),
        kbps(svc_wire.len(), 10),
        kbps(svc_wire.len(), 50)
    );
    println!(
        "  Plasmo v2:    {:.1} kbps/spk | 10 active={:.1} kbps | 50 active={:.1} kbps",
        kbps(pv_wire.len(), 1),
        kbps(pv_wire.len(), 10),
        kbps(pv_wire.len(), 50)
    );
}
