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

    private static volatile byte[] cachedPlasmoPublicKeyDer;

    /**
     * Builds a bytecode-verified Plasmo Voice 2.2.2 {@code PlayerInfoPacket}
     * ({@code PacketTcpCodec} ID {@code 0x0A}):
     * {@code [0x0A | voiceDisabled(false) | micMuted(false) | utf(mcVersion) | utf("2.2.2") | i32(pubKeyLen) | pubKey]}.
     */
    public static byte[] buildPlasmoPlayerInfoPacket(String mcVersion) {
        try {
            byte[] pubKey = cachedPlasmoPublicKeyDer;
            if (pubKey == null) {
                var kpg = java.security.KeyPairGenerator.getInstance("RSA");
                kpg.initialize(2048);
                pubKey = kpg.generateKeyPair().getPublic().getEncoded();
                cachedPlasmoPublicKeyDer = pubKey;
            }
            var baos = new java.io.ByteArrayOutputStream(64 + pubKey.length);
            var out = new java.io.DataOutputStream(baos);
            out.writeByte(0x0A); // PacketTcpCodec ID 10 = PlayerInfoPacket
            out.writeBoolean(false); // voiceDisabled
            out.writeBoolean(false); // microphoneMuted
            out.writeUTF(mcVersion == null ? "26.4.1" : mcVersion);
            out.writeUTF("2.2.2");
            out.writeInt(pubKey.length);
            out.write(pubKey);
            out.flush();
            return baos.toByteArray();
        } catch (Throwable t) {
            return new byte[]{0x0A, 0x00, 0x00};
        }
    }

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
