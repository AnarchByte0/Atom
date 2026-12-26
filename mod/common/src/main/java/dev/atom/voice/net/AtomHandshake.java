package dev.atom.voice.net;

/**
 * Simple-Voice-Chat-inspired Minecraft TCP handshake records for 0-RTT UDP session setup.
 * Keys travel over Minecraft's encrypted TCP channel so Atom needs no SDP, ICE/STUN, or DTLS.
 */
public final class AtomHandshake {
    private AtomHandshake() {}

    public static final int H264_HW_ENC = 1 << 0;
    public static final int H264_SW_ENC = 1 << 1;
    public static final int H264_HW_DEC = 1 << 2;
    public static final int H264_SW_DEC = 1 << 3;
    public static final int AV1_HW_ENC = 1 << 4;
    public static final int AV1_HW_DEC = 1 << 5;
    public static final int AV1_DAV1D_DEC = 1 << 6;
    public static final int OPUS_DRED = 1 << 7;

    public static final int UNIVERSAL_BASELINE =
            H264_SW_ENC | H264_SW_DEC | AV1_DAV1D_DEC | OPUS_DRED;

    public static final byte AUDIO_MODE_WHISPER = 0;
    public static final byte AUDIO_MODE_NORMAL = 1;
    public static final byte AUDIO_MODE_SHOUT = 2;
    public static final byte AUDIO_MODE_GROUP = 3;

    public static final byte VIDEO_CODEC_H264 = 0;
    public static final byte VIDEO_CODEC_AV1 = 1;

    public static final byte SPATIAL_LOW = 0;
    public static final byte SPATIAL_MID = 1;
    public static final byte SPATIAL_HIGH = 2;
    public static final byte SPATIAL_SCREEN = 3;

    public static final byte TEMPORAL_7_5_FPS = 0;
    public static final byte TEMPORAL_15_FPS = 1;
    public static final byte TEMPORAL_30_FPS = 2;

    public record ClientHello(int protocolVersion, int codecCaps) {}

    public record ServerSessionInit(
            String udpHost,
            int udpPort,
            short senderId,
            byte[] mediaKey,
            byte[] controlKey,
            byte keyEpoch
    ) {}

    public record PeerKeySync(short peerId, byte[] mediaKey, byte keyEpoch) {}

    public record PlayerStateSync(
            short playerId,
            double x,
            double y,
            double z,
            float yaw,
            float pitch,
            byte occlusion,
            byte roomSize
    ) {}
}
