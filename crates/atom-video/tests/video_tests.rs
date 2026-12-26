use atom_protocol::{CodecCaps, SpatialLayer, StreamType, TemporalLayer, VideoCodecId};
use atom_video::*;

#[test]
fn select_best_codec_prefers_av1_only_when_all_support() {
    let hw_av1_sender = CodecCaps(CodecCaps::AV1_HW_ENC | CodecCaps::H264_SW_ENC);
    let legacy_sender = CodecCaps(CodecCaps::H264_SW_ENC);
    let dav1d_viewer = CodecCaps(CodecCaps::AV1_DAV1D_DEC | CodecCaps::H264_SW_DEC);
    let h264_only_viewer = CodecCaps(CodecCaps::H264_SW_DEC);

    assert_eq!(
        select_best_codec(hw_av1_sender, [dav1d_viewer, dav1d_viewer]),
        VideoCodecId::Av1
    );
    assert_eq!(
        select_best_codec(hw_av1_sender, [dav1d_viewer, h264_only_viewer]),
        VideoCodecId::H264
    );
    assert_eq!(
        select_best_codec(legacy_sender, [dav1d_viewer]),
        VideoCodecId::H264
    );
}

#[test]
fn dynamic_fps_throttles_static_and_boosts_motion() {
    let mut ctrl = DynamicFpsController::new(4, 30, 3.0);
    let static_frame = vec![100u8; 64];
    let moved_frame = vec![120u8; 64];

    assert!(ctrl.should_encode(&static_frame, 0, false));
    assert!(!ctrl.should_encode(&static_frame, 50, false)); // too soon at 4 FPS (250ms)
    assert!(ctrl.should_encode(&static_frame, 260, false)); // static interval elapsed
    assert!(ctrl.should_encode(&moved_frame, 300, false)); // motion jumps to 30 FPS (33ms)
    assert!(ctrl.should_encode(&static_frame, 340, true)); // VAD keeps high FPS
}

#[test]
fn video_fragment_and_reassemble_roundtrip() {
    let frame = EncodedFrame {
        codec: VideoCodecId::H264,
        spatial_layer: SpatialLayer::Mid,
        temporal_layer: TemporalLayer::Fps15,
        is_keyframe: true,
        timestamp_us: 123_456,
        data: (0..3000).map(|i| (i % 251) as u8).collect(),
    };
    let mut frag = VideoFragmenter::new();
    let frags = frag.fragment(&frame, StreamType::VideoHead).unwrap();
    assert_eq!(frags.len(), 3);

    let mut reasm = VideoReassembler::new();
    // Out-of-order delivery
    assert!(reasm.push(frags[2].meta, frags[2].payload.clone()).unwrap().is_none());
    assert!(reasm.push(frags[0].meta, frags[0].payload.clone()).unwrap().is_none());
    let done = reasm.push(frags[1].meta, frags[1].payload.clone()).unwrap().unwrap();
    assert_eq!(done.codec, VideoCodecId::H264);
    assert_eq!(done.timestamp_us, 123_456);
    assert_eq!(done.data, frame.data);
}

#[test]
fn yuv420_circular_face_mask_flattens_corners() {
    let mut frame = Yuv420Frame::new(32, 32);
    frame.y.fill(210);
    frame.u.fill(90);
    frame.v.fill(180);
    let center_before = frame.y[16 * 32 + 16];

    apply_circular_face_mask_and_blur(&mut frame, 0.75);

    assert_eq!(frame.y[16 * 32 + 16], center_before); // center preserved
    assert!(frame.y[0] < center_before); // corner dimmed
    assert_eq!(frame.u[0], 128); // corner chroma neutralized
    assert_eq!(frame.v[0], 128);
}

#[test]
fn resize_rgba_cover_scales_and_sets_opaque_alpha() {
    let mut src = vec![0u8; 8 * 4 * 4];
    for px in src.as_chunks_mut::<4>().0 {
        px[0] = 200;
        px[1] = 100;
        px[2] = 50;
        px[3] = 123;
    }
    let mut dst = Vec::new();
    resize_rgba_cover(&src, 8, 4, 4, 4, &mut dst);
    assert_eq!(dst.len(), 4 * 4 * 4);
    assert_eq!(&dst[0..4], &[200, 100, 50, 255]);
}

#[test]
fn apply_rgba_face_mask_keeps_center_and_clears_corners() {
    let mut rgba = vec![255u8; 32 * 32 * 4];
    apply_rgba_face_mask(&mut rgba, 32, 32);
    let center_idx = (16 * 32 + 16) * 4;
    assert_eq!(rgba[center_idx + 3], 255);
    assert_eq!(rgba[3], 0);
}

#[test]
fn list_camera_devices_does_not_panic() {
    let _devs = list_camera_devices();
}

#[test]
fn compact_yuv_codec_roundtrip_and_compression() {
    let mut codec = CompactYuvCodec::new();
    let w = 64u32;
    let h = 48u32;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            rgba[i] = if x < w / 2 { 200 } else { 40 };
            rgba[i + 1] = if y < h / 2 { 160 } else { 60 };
            rgba[i + 2] = 90;
            rgba[i + 3] = 255;
        }
    }
    let encoded = codec.encode_rgba(w, h, &rgba).expect("encode ok");
    assert!(
        encoded.len() < rgba.len() / 6,
        "expected strong compression: {} vs {}",
        encoded.len(),
        rgba.len()
    );
    let (dw, dh, decoded) = CompactYuvCodec::decode_to_rgba(&encoded).expect("decode ok");
    assert_eq!((dw, dh), (w, h));
    assert_eq!(decoded.len(), rgba.len());
}
