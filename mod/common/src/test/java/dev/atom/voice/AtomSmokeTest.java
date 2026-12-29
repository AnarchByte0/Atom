package dev.atom.voice;

import com.sun.net.httpserver.HttpServer;
import dev.atom.voice.loader.GitHubModuleManager;
import dev.atom.voice.loader.ModuleManifest;
import dev.atom.voice.loader.Platform;
import dev.atom.voice.nativeapi.AtomNative;
import dev.atom.voice.net.AtomHandshake;
import dev.atom.voice.net.ServerProtocolDetector;
import dev.atom.voice.server.AtomServerConfig;
import dev.atom.voice.server.AtomServerSessionManager;
import dev.atom.voice.server.AtomWireCodec;

import java.lang.foreign.MemorySegment;
import java.net.InetSocketAddress;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.SecureRandom;
import java.util.Arrays;
import java.util.Set;

/**
 * Full end-to-end smoke test (lives in src/test so it never ships inside the mod JAR):
 * 1. Embedded HTTP server mimics GitHub Releases (`manifest.json` + SHA-256 verified `atom-core`).
 * 2. Verifies tampered SHA-256 is rejected with SecurityException.
 * 3. Loads cached `atom_ffi` cdylib via Java 25 FFM API (zero JNI) and checks ABI version.
 * 4. Queries real OS audio device counts via `cpal`.
 * 5. Tests encrypted Audio + multi-fragment encrypted Video (2500B) across live localhost UDP SFU.
 * 6. Verifies multi-protocol server detection priority (Atom > SVC > Plasmo > NONE).
 */
public final class AtomSmokeTest {
    // Screen-space size estimate for a video quad (formerly VulkanHeadVideoRenderer,
    // removed as dead code; this smoke test is its only caller).
    private static int estimateScreenPx(double distanceBlocks, double quadSizeBlocks, int viewportHeightPx, double fovDeg) {
        if (distanceBlocks <= 0.1) {
            return viewportHeightPx;
        }
        double halfFovRad = Math.toRadians(fovDeg * 0.5);
        double frustumHeightAtDist = 2.0 * distanceBlocks * Math.tan(halfFovRad);
        int px = (int) Math.round((quadSizeBlocks / frustumHeightAtDist) * viewportHeightPx);
        return Math.max(0, Math.min(viewportHeightPx, px));
    }

    private static byte[] randomKey(SecureRandom rng) {
        byte[] k = new byte[32];
        rng.nextBytes(k);
        return k;
    }

    public static void main(String[] args) throws Throwable {
        if (args.length < 1) {
            throw new IllegalArgumentException("Usage: AtomSmokeTest <path-to-atom_ffi.dll/.so/.dylib>");
        }
        Path libSource = Path.of(args[0]).toAbsolutePath();
        byte[] libBytes = Files.readAllBytes(libSource);
        String realSha = GitHubModuleManager.sha256File(libSource);
        Platform platform = Platform.detect();

        HttpServer server = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
        int httpPort = server.getAddress().getPort();
        String libUrl = "http://127.0.0.1:" + httpPort + "/atom_core";
        String manifestJson = """
                {
                  "version": "0.1.0",
                  "modules": {
                    "atom-core": {
                      "%s": { "url": "%s", "sha256": "%s", "size": %d }
                    }
                  }
                }
                """.formatted(platform.id(), libUrl, realSha, libBytes.length);

        server.createContext("/manifest.json", ex -> {
            byte[] body = manifestJson.getBytes(StandardCharsets.UTF_8);
            ex.sendResponseHeaders(200, body.length);
            ex.getResponseBody().write(body);
            ex.close();
        });
        server.createContext("/atom_core", ex -> {
            ex.sendResponseHeaders(200, libBytes.length);
            ex.getResponseBody().write(libBytes);
            ex.close();
        });
        server.start();

        Path tempCache = Files.createTempDirectory("atom-smoke-cache");
        MemorySegment sfu = MemorySegment.NULL;
        MemorySegment c1 = MemorySegment.NULL;
        MemorySegment c2 = MemorySegment.NULL;
        AtomNative nativeApi = null;

        try {
            String badManifestJson = manifestJson.replace(realSha, "0".repeat(64));
            GitHubModuleManager mgr = new GitHubModuleManager(
                    URI.create("http://127.0.0.1:" + httpPort + "/manifest.json"),
                    tempCache,
                    platform
            );
            boolean rejected = false;
            try {
                mgr.ensureModule(ModuleManifest.parse(badManifestJson), GitHubModuleManager.MODULE_CORE, null);
            } catch (SecurityException expected) {
                rejected = true;
            }
            if (!rejected) {
                throw new AssertionError("Expected SecurityException on tampered SHA-256");
            }

            Path oldVersionDir = tempCache.resolve("0.0.1").resolve(platform.id());
            Files.createDirectories(oldVersionDir);
            Files.writeString(oldVersionDir.resolve("old_module.bin"), "stale");

            ModuleManifest manifest = mgr.fetchManifest();
            Path downloaded = mgr.ensureModule(manifest, GitHubModuleManager.MODULE_CORE, null);
            if (Files.exists(tempCache.resolve("0.0.1"))) {
                throw new AssertionError("Expected old module version 0.0.1 to be pruned from cache");
            }
            if (!Files.isRegularFile(downloaded)) {
                throw new AssertionError("Expected current module version to remain cached");
            }
            nativeApi = new AtomNative(downloaded);
            nativeApi.verifyAbiVersion();

            int protoVer = nativeApi.protocolVersion();
            if (protoVer != 1) {
                throw new AssertionError("Unexpected protocol version: " + protoVer);
            }
            int inDevs = nativeApi.audioInputDeviceCount();
            int outDevs = nativeApi.audioOutputDeviceCount();
            int camDevs = nativeApi.cameraDeviceCount();
            String firstCam = camDevs > 0 ? nativeApi.cameraDeviceName(0) : "none";

            SecureRandom rng = new SecureRandom();
            byte[] mediaKey1 = randomKey(rng);
            byte[] ctrlKey1 = randomKey(rng);
            byte[] mediaKey2 = randomKey(rng);
            byte[] ctrlKey2 = randomKey(rng);

            sfu = nativeApi.sfuStart(0);
            int udpPort = nativeApi.sfuLocalPort(sfu);
            int caps1 = AtomHandshake.AV1_HW_ENC | AtomHandshake.UNIVERSAL_BASELINE;
            int caps2 = AtomHandshake.UNIVERSAL_BASELINE;
            nativeApi.sfuRegisterPeer(sfu, 1, ctrlKey1, caps1);
            nativeApi.sfuRegisterPeer(sfu, 2, ctrlKey2, caps2);

            c1 = nativeApi.clientCreate(udpPort, 1, mediaKey1, ctrlKey1, caps1);
            c2 = nativeApi.clientCreate(udpPort, 2, mediaKey2, ctrlKey2, caps2);
            nativeApi.clientAddPeerKey(c2, 1, mediaKey1);
            nativeApi.clientSendKeepalive(c1);
            nativeApi.clientSendKeepalive(c2);
            Thread.sleep(25);

            int screenPx = estimateScreenPx(5.0, 1.0, 1080, 70.0);
            nativeApi.clientSendVisibility(c2, 1, screenPx, 0, 0);
            Thread.sleep(20);

            byte[] audioSent = "atom-voice-frame-modular-java25-ffm".getBytes(StandardCharsets.UTF_8);
            nativeApi.clientSendAudio(c1, AtomHandshake.AUDIO_MODE_NORMAL, audioSent);

            AtomNative.PolledAudio audioRx = null;
            long deadline = System.currentTimeMillis() + 1000;
            while (System.currentTimeMillis() < deadline && audioRx == null) {
                audioRx = nativeApi.clientPollAudio(c2, 1200);
                if (audioRx == null) Thread.sleep(5);
            }
            if (audioRx == null || audioRx.senderId() != 1 || !Arrays.equals(audioRx.payload(), audioSent)) {
                throw new AssertionError("Audio round-trip failed");
            }

            byte[] videoSent = new byte[2500];
            for (int i = 0; i < videoSent.length; i++) {
                videoSent[i] = (byte) ((i * 31) & 0xFF);
            }
            nativeApi.clientSendVideoFrame(
                    c1, AtomHandshake.VIDEO_CODEC_H264, AtomHandshake.SPATIAL_HIGH,
                    AtomHandshake.TEMPORAL_15_FPS, true, 42_000, videoSent
            );

            AtomNative.PolledVideo videoRx = null;
            deadline = System.currentTimeMillis() + 1000;
            while (System.currentTimeMillis() < deadline && videoRx == null) {
                videoRx = nativeApi.clientPollVideoFrame(c2, 4096);
                if (videoRx == null) Thread.sleep(5);
            }
            if (videoRx == null
                    || videoRx.senderId() != 1
                    || videoRx.codec() != AtomHandshake.VIDEO_CODEC_H264
                    || videoRx.timestampUs() != 42_000
                    || !Arrays.equals(videoRx.payload(), videoSent)) {
                throw new AssertionError("Video round-trip failed");
            }

            if (ServerProtocolDetector.detect(Set.of(
                    ServerProtocolDetector.CHANNEL_ATOM,
                    ServerProtocolDetector.CHANNEL_SVC,
                    ServerProtocolDetector.CHANNEL_PLASMO)) != ServerProtocolDetector.ProtocolKind.ATOM) {
                throw new AssertionError("Expected ATOM priority");
            }
            if (ServerProtocolDetector.detect(Set.of(ServerProtocolDetector.CHANNEL_SVC))
                    != ServerProtocolDetector.ProtocolKind.SVC_COMPAT) {
                throw new AssertionError("Expected SVC_COMPAT");
            }
            if (ServerProtocolDetector.detect(Set.of(ServerProtocolDetector.CHANNEL_PLASMO))
                    != ServerProtocolDetector.ProtocolKind.PLASMO_COMPAT) {
                throw new AssertionError("Expected PLASMO_COMPAT");
            }
            if (ServerProtocolDetector.detect(Set.of()) != ServerProtocolDetector.ProtocolKind.NONE) {
                throw new AssertionError("Expected NONE");
            }

            // 7. Verify shared AtomServerConfig + AtomWireCodec + AtomServerSessionManager (Paper/Velocity/Fabric/NeoForge)
            Path cfgFile = tempCache.resolve("atom-server.properties");
            AtomServerConfig sCfg = new AtomServerConfig();
            sCfg.udpPort = 25555;
            sCfg.udpHost = "voice.example.org";
            sCfg.save(cfgFile);
            AtomServerConfig sCfg2 = new AtomServerConfig();
            sCfg2.load(cfgFile);
            if (sCfg2.udpPort != 25555 || !"voice.example.org".equals(sCfg2.udpHost)) {
                throw new AssertionError("AtomServerConfig roundtrip failed");
            }

            byte[] hBytes = AtomWireCodec.encodeClientHello(new AtomWireCodec.ClientHello(1, AtomHandshake.UNIVERSAL_BASELINE));
            var hDec = AtomWireCodec.decodeClientHello(hBytes);
            if (hDec.protocolVersion() != 1 || hDec.codecCaps() != AtomHandshake.UNIVERSAL_BASELINE) {
                throw new AssertionError("ClientHello wire roundtrip failed");
            }

            byte[] siBytes = AtomWireCodec.encodeSessionInit(new AtomWireCodec.SessionInit("mc.local", 24454, 7, mediaKey1, ctrlKey1, (byte) 1));
            var siDec = AtomWireCodec.decodeSessionInit(siBytes);
            if (siDec.udpPort() != 24454 || siDec.senderId() != 7 || !Arrays.equals(siDec.mediaKey(), mediaKey1)) {
                throw new AssertionError("SessionInit wire roundtrip failed");
            }

            java.util.UUID u1 = java.util.UUID.randomUUID();
            java.util.UUID u2 = java.util.UUID.randomUUID();
            byte[] pkBytes = AtomWireCodec.encodePeerKey(new AtomWireCodec.PeerKey(3, u1, "Steve", mediaKey1, (byte) 0, false));
            var pkDec = AtomWireCodec.decodePeerKey(pkBytes);
            if (pkDec.peerId() != 3 || !u1.equals(pkDec.playerUuid()) || !"Steve".equals(pkDec.playerName())) {
                throw new AssertionError("PeerKey wire roundtrip failed");
            }

            byte[] gaBytes = AtomWireCodec.encodeGroupAction(new AtomWireCodec.GroupAction(AtomWireCodec.GROUP_OP_CREATE, "", "Raid", "pw", (short) 2));
            var gaDec = AtomWireCodec.decodeGroupAction(gaBytes);
            if (gaDec.op() != AtomWireCodec.GROUP_OP_CREATE || !"Raid".equals(gaDec.name()) || !"pw".equals(gaDec.password()) || gaDec.groupType() != 2) {
                throw new AssertionError("GroupAction wire roundtrip failed");
            }

            AtomServerSessionManager mgrSrv = new AtomServerSessionManager();
            var r1 = mgrSrv.onClientHello(u1, "Steve", 1, AtomHandshake.UNIVERSAL_BASELINE);
            var r2 = mgrSrv.onClientHello(u2, "Alex", 1, AtomHandshake.UNIVERSAL_BASELINE);
            if (r1 == null || r2 == null || r2.existingPeersForJoiner().size() != 1) {
                throw new AssertionError("AtomServerSessionManager peer exchange failed");
            }
            mgrSrv.onGroupAction(u1, AtomWireCodec.GROUP_OP_CREATE, "", "Team", "secret", (short) 2);
            String gid = mgrSrv.groupSyncFor(u1).activeGroupId();
            boolean wrongOk = mgrSrv.onGroupAction(u2, AtomWireCodec.GROUP_OP_JOIN, gid, "", "wrong", (short) 0);
            if (wrongOk || !mgrSrv.groupSyncFor(u2).activeGroupId().isEmpty()) {
                throw new AssertionError("Expected wrong group password to be rejected");
            }
            boolean rightOk = mgrSrv.onGroupAction(u2, AtomWireCodec.GROUP_OP_JOIN, gid, "", "secret", (short) 0);
            if (!rightOk || !gid.equals(mgrSrv.groupSyncFor(u2).activeGroupId())) {
                throw new AssertionError("Expected correct group password to join");
            }
            byte[] gsBytes = AtomWireCodec.encodeGroupSync(mgrSrv.groupSyncFor(u2));
            var gsDec = AtomWireCodec.decodeGroupSync(gsBytes);
            if (gsDec.groups().size() != 1
                    || gsDec.groups().get(0).memberCount() != 2
                    || gsDec.groups().get(0).groupType() != 2
                    || gsDec.activeGroupMembers().size() != 2
                    || !gsDec.groupsEnabled()
                    || gsDec.wrongPassword()) {
                throw new AssertionError("GroupSync wire roundtrip failed");
            }
            if (mgrSrv.onPlayerDisconnect(u1, "Steve") == null) {
                throw new AssertionError("Expected PeerKey(removed=true) on disconnect");
            }

            // 8. Verify SVC categories config, server broadcast/sculk config, /atom broadcast, and AtomVoiceClientApi
            dev.atom.voice.config.AtomConfig cc = new dev.atom.voice.config.AtomConfig();
            cc.customAudioVolume = 0.65f;
            cc.setCategoryVolume("music_discs", 0.4f);
            Path ccFile = tempCache.resolve("atom.properties");
            cc.save(ccFile);
            dev.atom.voice.config.AtomConfig cc2 = new dev.atom.voice.config.AtomConfig();
            cc2.load(ccFile);
            if (Math.abs(cc2.customAudioVolume - 0.65f) > 0.001f || Math.abs(cc2.categoryVolume("music_discs") - 0.4f) > 0.001f) {
                throw new AssertionError("AtomConfig customAudioVolume/categoryVolumes roundtrip failed");
            }

            sCfg.allowBroadcast = false;
            sCfg.sculkActivation = true;
            sCfg.save(cfgFile);
            AtomServerConfig sCfg3 = new AtomServerConfig();
            sCfg3.load(cfgFile);
            if (sCfg3.allowBroadcast || !sCfg3.sculkActivation) {
                throw new AssertionError("AtomServerConfig allowBroadcast/sculkActivation roundtrip failed");
            }

            java.util.UUID bcUser = java.util.UUID.randomUUID();
            boolean bcOn = mgrSrv.toggleBroadcast(bcUser);
            if (!bcOn || !mgrSrv.isBroadcasting(bcUser) || mgrSrv.effectiveVoiceRadius(500, 0, 500) < 9000.0) {
                throw new AssertionError("Broadcast zone enable failed");
            }
            boolean bcOff = mgrSrv.toggleBroadcast(bcUser);
            if (bcOff || mgrSrv.isBroadcasting(bcUser)) {
                throw new AssertionError("Broadcast zone disable failed");
            }
            mgrSrv.config().allowBroadcast = true;
            boolean cmdOk = dev.atom.voice.server.AtomServerCommands.execute(mgrSrv, new dev.atom.voice.server.AtomServerCommands.PlatformAdapter() {
                @Override public java.util.UUID senderUuid() { return bcUser; }
                @Override public String senderName() { return "Admin"; }
                @Override public boolean isAdmin() { return true; }
                @Override public double[] senderPosition() { return new double[]{0, 64, 0}; }
                @Override public java.util.UUID findOnlinePlayerUuid(String name) { return null; }
                @Override public String findOnlinePlayerName(java.util.UUID uuid) { return null; }
                @Override public void sendFeedback(String message, boolean broadcastToOps) {}
                @Override public void sendError(String message) { throw new AssertionError("Unexpected command error: " + message); }
                @Override public void sendToPlayer(java.util.UUID playerUuid, String message) {}
            }, new String[]{"broadcast"});
            if (!cmdOk || !mgrSrv.isBroadcasting(bcUser)) {
                throw new AssertionError("/atom broadcast command failed");
            }
            mgrSrv.toggleBroadcast(bcUser);

            // Verify /atom screen add|list|remove
            var screenAdapter = new dev.atom.voice.server.AtomServerCommands.PlatformAdapter() {
                @Override public java.util.UUID senderUuid() { return bcUser; }
                @Override public String senderName() { return "Admin"; }
                @Override public boolean isAdmin() { return true; }
                @Override public double[] senderPosition() { return new double[]{10, 64, 20}; }
                @Override public java.util.UUID findOnlinePlayerUuid(String name) { return null; }
                @Override public String findOnlinePlayerName(java.util.UUID uuid) { return null; }
                @Override public void sendFeedback(String message, boolean broadcastToOps) {}
                @Override public void sendError(String message) { throw new AssertionError("Unexpected screen error: " + message); }
                @Override public void sendToPlayer(java.util.UUID playerUuid, String message) {}
            };
            if (!dev.atom.voice.server.AtomServerCommands.execute(mgrSrv, screenAdapter, new String[]{"screen", "add", "stage", "6", "3.5"})
                    || mgrSrv.listWorldScreens().size() != 1) {
                throw new AssertionError("/atom screen add failed");
            }
            if (!dev.atom.voice.server.AtomServerCommands.execute(mgrSrv, screenAdapter, new String[]{"screen", "list"})
                    || !dev.atom.voice.server.AtomServerCommands.execute(mgrSrv, screenAdapter, new String[]{"screen", "remove", "stage"})
                    || !mgrSrv.listWorldScreens().isEmpty()) {
                throw new AssertionError("/atom screen list/remove failed");
            }

            if (!"NONE".equals(dev.atom.voice.api.AtomVoiceClientApi.activeProtocol())) {
                throw new AssertionError("Expected unbound AtomVoiceClientApi protocol NONE");
            }

            // Verify new Rust FFI modules (SessionManager, AtomClientEngine, SVC migration, HUD anim)
            java.lang.foreign.MemorySegment sm = nativeApi.sessionMgrCreate();
            try {
                int sid = nativeApi.sessionMgrJoin(sm, new byte[16], "SmokePeer");
                if (sid <= 0 || nativeApi.sessionMgrPeerCount(sm) != 1) {
                    throw new AssertionError("Rust SessionManager join/count failed");
                }
                if (!nativeApi.sessionMgrToggleBroadcast(sm, sid) || !nativeApi.sessionMgrLeave(sm, sid) || nativeApi.sessionMgrPeerCount(sm) != 0) {
                    throw new AssertionError("Rust SessionManager broadcast/leave failed");
                }
            } finally {
                nativeApi.sessionMgrDestroy(sm);
            }
            java.lang.foreign.MemorySegment eng = nativeApi.clientEngineCreate();
            try {
                long lod = nativeApi.clientEngineVideoLodMs(eng, 1, 1000L);
                if (lod < 0) throw new AssertionError("Rust AtomClientEngine LOD failed");
            } finally {
                nativeApi.clientEngineDestroy(eng);
            }
            int svcCount = nativeApi.compatCountSvcVolumes("# comment\n12345678-1234-1234-1234-1234567890ab=1.2\n");
            if (svcCount != 1) {
                throw new AssertionError("Rust compatCountSvcVolumes expected 1, got " + svcCount);
            }
            float[] anim = nativeApi.audioHudAnimStep(0.0f, 1.0f, 16.0f, 250L);
            if (anim[0] <= 0.2f || anim[1] < 0.25f || anim[1] > 1.0f) {
                throw new AssertionError("Rust audioHudAnimStep out of range: " + anim[0] + ", " + anim[1]);
            }
            java.util.concurrent.atomic.AtomicBoolean heardEvt = new java.util.concurrent.atomic.AtomicBoolean(false);
            dev.atom.voice.api.AtomVoiceClientApi.registerSpeakingListener((id, sp) -> {
                if (bcUser.equals(id) && sp) heardEvt.set(true);
            });
            dev.atom.voice.api.AtomVoiceClientApi.notifySpeakingState(bcUser, true);
            if (!heardEvt.get()) {
                throw new AssertionError("AtomVoiceClientApi speaking listener did not fire");
            }

            // Verify AtomVoiceServerApi addon bridge
            java.util.concurrent.atomic.AtomicBoolean srvConnected = new java.util.concurrent.atomic.AtomicBoolean(false);
            java.util.concurrent.atomic.AtomicBoolean srvAudio = new java.util.concurrent.atomic.AtomicBoolean(false);
            dev.atom.voice.api.AtomVoiceServerApi.registerConnectListener(id -> {
                if (u1.equals(id)) srvConnected.set(true);
            });
            dev.atom.voice.api.AtomVoiceServerApi.registerCustomAudioListener(evt -> {
                if ("music_discs".equals(evt.categoryId()) && evt.opusFrame().length == 3) {
                    srvAudio.set(true);
                }
            });
            if (!dev.atom.voice.api.AtomVoiceServerApi.registerVolumeCategory("music_discs", "Music Discs", "AudioPlayer discs")
                    || !"Music Discs".equals(dev.atom.voice.api.AtomVoiceServerApi.getVolumeCategories().get("music_discs"))) {
                throw new AssertionError("AtomVoiceServerApi volume category registration failed");
            }
            dev.atom.voice.api.AtomVoiceServerApi.notifyConnected(u1);
            boolean audioDispatched = dev.atom.voice.api.AtomVoiceServerApi.broadcastCustomAudio(
                    "music_discs", "overworld", 0, 64, 0, 32.0f, new byte[]{1, 2, 3}
            );
            if (!srvConnected.get() || !srvAudio.get() || !audioDispatched) {
                throw new AssertionError("AtomVoiceServerApi connect/custom audio dispatch failed");
            }
            if (!dev.atom.voice.api.AtomVoiceServerApi.unregisterVolumeCategory("music_discs")) {
                throw new AssertionError("AtomVoiceServerApi volume category unregistration failed");
            }

            AtomNative.ClientStats c2Stats = nativeApi.clientStats(c2);
            System.out.println("PASS: Atom modular HTTP(SHA-256) + Java 25 FFM (ABI v" + nativeApi.abiVersion()
                    + ") + Rust SFU + 2-player E2E + CompatDetector (platform=" + platform.id()
                    + ", proto=v" + protoVer
                    + ", audioDevs=" + inDevs + "/" + outDevs
                    + ", cameras=" + camDevs + " (" + firstCam + ")"
                    + ", screenPx=" + screenPx
                    + ", audioBytes=" + audioRx.payload().length
                    + ", videoBytes=" + videoRx.payload().length
                    + ", pingMs=" + c2Stats.pingMs()
                    + ", rxKbps=" + c2Stats.rxKbps() + ")");
        } finally {
            if (nativeApi != null) {
                if (!c1.equals(MemorySegment.NULL)) nativeApi.clientDestroy(c1);
                if (!c2.equals(MemorySegment.NULL)) nativeApi.clientDestroy(c2);
                if (!sfu.equals(MemorySegment.NULL)) nativeApi.sfuStop(sfu);
            }
            server.stop(0);
        }
    }
}
