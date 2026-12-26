use atom_audio::*;
use atom_protocol::AudioMode;

#[test]
fn pcm16_roundtrip() {
    let mut codec = Pcm16Codec;
    let src: Vec<i16> = vec![0, 1200, -1200, i16::MAX, i16::MIN];
    let mut encoded = Vec::new();
    codec.encode(&src, &mut encoded).unwrap();
    let mut decoded = Vec::new();
    codec.decode(&encoded, &mut decoded).unwrap();
    assert_eq!(src, decoded);
}

#[test]
fn jitter_buffer_reorders_and_signals_loss() {
    let mut jb = AdaptiveJitterBuffer::new(40, 120);
    jb.push(1, vec![1], 0);
    assert_eq!(jb.pop(), JitterPop::Buffering);
    jb.push(3, vec![3], 20);
    // target is 2 frames (40 ms), ready to pop seq 1
    assert_eq!(jb.pop(), JitterPop::Frame(vec![1]));
    // seq 2 missing while seq 3 is present -> PLC signal
    assert_eq!(jb.pop(), JitterPop::PacketLoss);
    assert_eq!(jb.pop(), JitterPop::Frame(vec![3]));
    assert_eq!(jb.pop(), JitterPop::Buffering);
}

#[test]
fn occlusion_and_reverb_modify_signal() {
    let mut occ = OcclusionLowPass::new();
    let mut samples: Vec<f32> = (0..64).map(|i| if i % 2 == 0 { 1.0 } else { -1.0 }).collect();
    occ.process(&mut samples, 0.9);
    // Heavily muffled alternating signal should have much lower peak amplitude
    assert!(samples.iter().all(|s| s.abs() < 0.5));

    let mut rev = CaveReverb::new(48_000);
    let mut impulse = vec![0.0; 4000];
    impulse[0] = 1.0;
    rev.process(&mut impulse, 0.8);
    // Tail should have non-zero echo after impulse
    assert!(impulse[1000..].iter().any(|s| s.abs() > 0.001));
}

#[test]
fn spatial_panner_and_vad() {
    let (l, r) = SpatialPanner::compute_gains(AudioMode::Normal, 0.0, 0.0);
    assert!((l - r).abs() < 1e-5 && l > 0.5);
    assert_eq!(SpatialPanner::compute_gains(AudioMode::Whisper, 10.0, 0.0), (0.0, 0.0));
    assert_eq!(SpatialPanner::compute_gains(AudioMode::Group, 999.0, 1.0), (1.0, 1.0));

    let mut vad = Vad::new(0.02, 2);
    let loud = vec![10_000i16; 160];
    let silent = vec![0i16; 160];
    assert!(vad.is_speech(&loud));
    assert!(vad.is_speech(&silent)); // hangover 1
    assert!(vad.is_speech(&silent)); // hangover 2
    assert!(!vad.is_speech(&silent)); // expired
}

#[test]
fn rnnoise_denoiser_processes_480_sample_frame() {
    let mut denoiser = RnNoiseDenoiser::new();
    let mut frame = vec![0i16; RNNOISE_FRAME_SIZE];
    // Low-level steady noise
    for (i, s) in frame.iter_mut().enumerate() {
        *s = if i % 2 == 0 { 120 } else { -120 };
    }
    let vad = denoiser.process_pcm16(&mut frame);
    assert!((0.0..=1.0).contains(&vad));
    assert_eq!(denoiser.mode(), DenoiserMode::RnNoise);
}

#[test]
fn audio_device_enumeration_does_not_panic() {
    let _inputs = AudioDeviceManager::list_input_devices();
    let _outputs = AudioDeviceManager::list_output_devices();
}

#[test]
fn ima_adpcm_compression_dtx_and_plc() {
    let mut codec = ImaAdpcmVoiceCodec::new();
    let mut enc = Vec::new();
    let mut dec = Vec::new();

    // Silence -> 1-byte DTX packet
    let silence = vec![0i16; 960];
    codec.encode(&silence, &mut enc).unwrap();
    assert!(ImaAdpcmVoiceCodec::is_dtx_packet(&enc));
    codec.decode(&enc, &mut dec).unwrap();
    assert_eq!(dec.len(), 960);

    // Speech-like sine wave -> ~4x smaller than PCM16 (1920 B -> 486 B)
    let wave: Vec<i16> = (0..960)
        .map(|i| ((i as f32 * 0.08).sin() * 12_000.0) as i16)
        .collect();
    codec.encode(&wave, &mut enc).unwrap();
    assert!(enc.len() < 500, "expected compressed < 500B, got {}", enc.len());
    codec.decode(&enc, &mut dec).unwrap();
    assert_eq!(dec.len(), 960);

    // PLC fades out smoothly instead of hard zeroing
    let mut plc = Vec::new();
    codec.conceal_loss(960, &mut plc);
    assert_eq!(plc.len(), 960);
    assert!(plc.iter().any(|&s| s.abs() > 10));
}
