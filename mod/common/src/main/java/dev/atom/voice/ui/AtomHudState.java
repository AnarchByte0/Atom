package dev.atom.voice.ui;

/**
 * Loader-agnostic UI/HUD and Debug Telemetry state shared by Fabric and NeoForge.
 */
public final class AtomHudState {
    public enum DenoiserMode {
        OFF, RNNOISE, DEEPFILTER_PRO
    }

    public volatile boolean micMuted = false;
    public volatile boolean deafened = false;
    public volatile boolean whispering = false;
    public volatile boolean cameraEnabled = false;
    public volatile DenoiserMode denoiserMode = DenoiserMode.RNNOISE;

    public volatile String downloadingModule = "";
    public volatile int downloadPercent = 0;

    // Debug Telemetry Overlay fields
    public volatile String activeProtocol = "NONE";
    public volatile String udpEndpoint = "";
    public volatile boolean udpConnected = false;
    public volatile boolean micUnavailable = false;
    public volatile boolean cameraBusy = false;
    public volatile int udpPingMs = 0;
    public volatile float packetLossPercent = 0.0f;
    public volatile int rxBitrateKbps = 0;
    public volatile int txBitrateKbps = 0;
    public volatile String activeVideoCodec = "H.264";
}
