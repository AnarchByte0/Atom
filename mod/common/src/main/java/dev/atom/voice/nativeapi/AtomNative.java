package dev.atom.voice.nativeapi;

import java.lang.foreign.*;
import java.lang.invoke.MethodHandle;
import java.nio.file.Path;

/**
 * Zero-JNI Java 25 Project Panama (FFM API) bindings to the Rust `atom_ffi` cdylib.
 */
public final class AtomNative {
    private final SymbolLookup lookup;
    private final Linker linker;

    private final MethodHandle protocolVersion;
    private final MethodHandle abiVersion;
    private final MethodHandle audioInputDeviceCount;
    private final MethodHandle audioOutputDeviceCount;
    private final MethodHandle audioInputDeviceName;
    private final MethodHandle audioOutputDeviceName;
    private final MethodHandle loopbackStart;
    private final MethodHandle loopbackSetParams;
    private final MethodHandle loopbackSetOpusMode;
    private final MethodHandle loopbackSetMonitor;
    private final MethodHandle loopbackSetAgc;
    private final MethodHandle loopbackSetFxFlags;
    private final MethodHandle loopbackTriggerSquelch;
    private final MethodHandle loopbackStartRecording;
    private final MethodHandle loopbackStopRecording;
    private final MethodHandle loopbackIsRecording;
    private final MethodHandle videoHwBackend;
    private final MethodHandle videoHwDisabled;
    private final MethodHandle videoHwHasAv1Encode;
    private final MethodHandle videoSetHwEncode;
    private final MethodHandle videoSetPreferAv1;
    private final MethodHandle videoSetPreferAv1Decode;
    private final MethodHandle screenDecodeRgba;
    private final MethodHandle screenRemove;
    private final MethodHandle uiPollState;
    private final MemorySegment uiStateBuf = Arena.ofAuto().allocate(16);
    private final MethodHandle loopbackLevel;
    private final MethodHandle loopbackSpeechProb;
    private final MethodHandle loopbackPollTxAudio;
    private final MethodHandle loopbackPushRxAudio;
    private final MethodHandle loopbackSetPeerSpatial;
    private final MethodHandle loopbackSetPeerSpatial3d;
    private final MethodHandle loopbackRemovePeer;
    private final MethodHandle loopbackStop;

    private final MethodHandle cameraDeviceCount;
    private final MethodHandle cameraDeviceName;
    private final MethodHandle cameraStart;
    private final MethodHandle cameraSetFaceMask;
    private final MethodHandle cameraPollFrame;
    private final MethodHandle videoEncodeRgba;
    private final MethodHandle videoEncodeScaledRgba;
    private final MethodHandle videoDecodeRgba;
    private final MethodHandle videoDecodeRgbaForPeer;
    private final MethodHandle videoDecodeAbgrForPeer;
    private final MethodHandle videoDecodeYuv420ForPeer;
    private final MethodHandle audioSmoothAcoustics;
    private final MethodHandle loopbackUpdatePeersBatch;
    private final MethodHandle videoRemoveDecoder;
    private final MethodHandle cameraRequestKeyframe;
    private final MethodHandle cameraStop;

    private final MethodHandle sfuStart;
    private final MethodHandle sfuStartAddr;
    private final MethodHandle sfuSetLimits;
    private final MethodHandle sfuSetPeerMuted;
    private final MethodHandle sfuSetPeerGroup;
    private final MethodHandle sfuSetPeerAudioRadius;
    private final MethodHandle sfuPollSpeakingPeers;
    private final MethodHandle sfuRotatePeerKey;
    private final MethodHandle sfuLocalPort;
    private final MethodHandle sfuRegisterPeer;
    private final MethodHandle sfuSetPeerMediaKey;
    private final MethodHandle sfuRegisterSvcPeer;
    private final MethodHandle sfuUpdatePeerPosition;
    private final MethodHandle sfuBroadcastCustomAudio;
    private final MethodHandle sfuRemovePeer;
    private final MethodHandle sfuStop;

    private final MethodHandle clientCreate;
    private final MethodHandle clientCreateAddr;
    private final MethodHandle clientAddPeerKey;
    private final MethodHandle clientRemovePeerKey;
    private final MethodHandle clientStats;
    private final MethodHandle clientSendKeepalive;
    private final MethodHandle clientSendVisibility;
    private final MethodHandle clientSendAudio;
    private final MethodHandle clientSendVideoFrame;
    private final MethodHandle clientPollAudio;
    private final MethodHandle clientPollVideoFrame;
    private final MethodHandle clientIsVideoPaused;
    private final MethodHandle clientRequestKeyframe;
    private final MethodHandle clientTakeKeyframeRequest;
    private final MethodHandle clientTargetVideoMode;
    private final MethodHandle clientDestroy;

    private final MethodHandle compatCreate;
    private final MethodHandle compatSendKeepalive;
    private final MethodHandle compatSendAudio;
    private final MethodHandle compatPollAudio;
    private final MethodHandle compatIsAuthenticated;
    private final MethodHandle compatDestroy;
    private final MethodHandle compatCountSvcVolumes;

    private final MethodHandle sessionMgrCreate;
    private final MethodHandle sessionMgrDestroy;
    private final MethodHandle sessionMgrJoin;
    private final MethodHandle sessionMgrLeave;
    private final MethodHandle sessionMgrToggleBroadcast;
    private final MethodHandle sessionMgrPeerCount;

    private final MethodHandle clientEngineCreate;
    private final MethodHandle clientEngineDestroy;
    private final MethodHandle clientEngineMarkSpeaking;
    private final MethodHandle clientEngineIsSpeaking;
    private final MethodHandle clientEngineVideoLodMs;

    private final MethodHandle audioHudAnimStep;
    private final MethodHandle audioComputeSpatial3d;

    public static final int EXPECTED_ABI_VERSION = 1;
    public static final int STATUS_OK = 0;
    public static final int STATUS_NULL_PTR = -1;
    public static final int STATUS_INVALID_ARG = -2;
    public static final int STATUS_BUFFER_TOO_SMALL = -3;
    public static final int STATUS_NETWORK_ERROR = -4;
    public static final int STATUS_INTERNAL_PANIC = -99;

    public AtomNative(Path libraryPath) {
        this(libraryPath, false);
    }

    public AtomNative(Path libraryPath, boolean serverOnly) {
        this.linker = Linker.nativeLinker();
        this.lookup = SymbolLookup.libraryLookup(libraryPath, Arena.global());

        this.protocolVersion = downcall("atom_protocol_version",
                FunctionDescriptor.of(ValueLayout.JAVA_INT));
        this.abiVersion = downcall("atom_abi_version",
                FunctionDescriptor.of(ValueLayout.JAVA_INT));
        if (serverOnly) {
            this.audioInputDeviceCount = null;
            this.audioOutputDeviceCount = null;
            this.audioInputDeviceName = null;
            this.audioOutputDeviceName = null;
            this.loopbackStart = null;
            this.loopbackSetParams = null;
            this.loopbackSetOpusMode = null;
            this.loopbackSetMonitor = null;
            this.loopbackSetAgc = null;
            this.loopbackSetFxFlags = null;
            this.loopbackTriggerSquelch = null;
            this.loopbackStartRecording = null;
            this.loopbackStopRecording = null;
            this.loopbackIsRecording = null;
            this.videoHwBackend = null;
            this.videoHwDisabled = null;
            this.videoHwHasAv1Encode = null;
            this.videoSetHwEncode = null;
            this.videoSetPreferAv1 = null;
            this.videoSetPreferAv1Decode = null;
            this.screenDecodeRgba = null;
            this.screenRemove = null;
            this.uiPollState = null;
            this.loopbackLevel = null;
            this.loopbackSpeechProb = null;
            this.loopbackPollTxAudio = null;
            this.loopbackPushRxAudio = null;
            this.loopbackSetPeerSpatial = null;
            this.loopbackSetPeerSpatial3d = null;
            this.loopbackRemovePeer = null;
            this.loopbackStop = null;
            this.cameraDeviceCount = null;
            this.cameraDeviceName = null;
            this.cameraStart = null;
            this.cameraSetFaceMask = null;
            this.cameraPollFrame = null;
            this.videoEncodeRgba = null;
            this.videoEncodeScaledRgba = null;
            this.videoDecodeRgba = null;
            this.videoDecodeRgbaForPeer = null;
            this.videoDecodeAbgrForPeer = null;
            this.audioSmoothAcoustics = null;
            this.loopbackUpdatePeersBatch = null;
            this.videoDecodeYuv420ForPeer = null;
            this.videoRemoveDecoder = null;
            this.cameraRequestKeyframe = null;
            this.cameraStop = null;
        } else {
        this.audioInputDeviceCount = optionalDowncall("atom_audio_input_device_count",
                FunctionDescriptor.of(ValueLayout.JAVA_INT));
        this.audioOutputDeviceCount = optionalDowncall("atom_audio_output_device_count",
                FunctionDescriptor.of(ValueLayout.JAVA_INT));
        this.audioInputDeviceName = optionalDowncall("atom_audio_input_device_name",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));
        this.audioOutputDeviceName = optionalDowncall("atom_audio_output_device_name",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));
        this.loopbackStart = optionalDowncall("atom_loopback_start",
                FunctionDescriptor.of(ValueLayout.ADDRESS, ValueLayout.JAVA_INT, ValueLayout.JAVA_INT));
        this.loopbackSetParams = optionalDowncall("atom_loopback_set_params",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_FLOAT, ValueLayout.JAVA_FLOAT, ValueLayout.JAVA_BYTE, ValueLayout.JAVA_BYTE));
        this.loopbackSetOpusMode = optionalDowncall("atom_loopback_set_opus_mode",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_BYTE));
        this.loopbackSetMonitor = optionalDowncall("atom_loopback_set_monitor",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_BYTE));
        this.loopbackSetAgc = optionalDowncall("atom_loopback_set_agc",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_BYTE));
        this.loopbackSetFxFlags = optionalDowncall("atom_loopback_set_fx_flags",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_BYTE));
        this.loopbackTriggerSquelch = optionalDowncall("atom_loopback_trigger_squelch",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_BYTE));
        this.loopbackStartRecording = optionalDowncall("atom_loopback_start_recording",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));
        this.loopbackStopRecording = optionalDowncall("atom_loopback_stop_recording",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS));
        this.loopbackIsRecording = optionalDowncall("atom_loopback_is_recording",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS));
        this.videoHwBackend = optionalDowncall("atom_video_hw_backend",
                FunctionDescriptor.of(ValueLayout.JAVA_INT));
        this.videoHwDisabled = optionalDowncall("atom_video_hw_disabled",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS));
        this.videoHwHasAv1Encode = optionalDowncall("atom_video_hw_has_av1_encode",
                FunctionDescriptor.of(ValueLayout.JAVA_INT));
        this.videoSetHwEncode = optionalDowncall("atom_video_set_hw_encode",
                FunctionDescriptor.ofVoid(ValueLayout.JAVA_BYTE));
        this.videoSetPreferAv1 = optionalDowncall("atom_video_set_prefer_av1",
                FunctionDescriptor.ofVoid(ValueLayout.JAVA_BYTE));
        this.videoSetPreferAv1Decode = optionalDowncall("atom_video_set_prefer_av1_decode",
                FunctionDescriptor.ofVoid(ValueLayout.JAVA_BYTE));
        this.screenDecodeRgba = optionalDowncall("atom_screen_decode_rgba",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG,
                        ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));
        this.screenRemove = optionalDowncall("atom_screen_remove",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.JAVA_INT));
        this.uiPollState = optionalDowncall("atom_ui_poll_state",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_FLOAT, ValueLayout.JAVA_FLOAT, ValueLayout.JAVA_BYTE, ValueLayout.JAVA_BYTE, ValueLayout.ADDRESS));
        this.loopbackLevel = optionalDowncall("atom_loopback_level",
                FunctionDescriptor.of(ValueLayout.JAVA_FLOAT, ValueLayout.ADDRESS));
        this.loopbackSpeechProb = optionalDowncall("atom_loopback_speech_prob",
                FunctionDescriptor.of(ValueLayout.JAVA_FLOAT, ValueLayout.ADDRESS));
        this.loopbackPollTxAudio = optionalDowncall("atom_loopback_poll_tx_audio",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));
        this.loopbackPushRxAudio = optionalDowncall("atom_loopback_push_rx_audio",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_SHORT, ValueLayout.JAVA_LONG, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));
        this.loopbackSetPeerSpatial = optionalDowncall("atom_loopback_set_peer_spatial",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_SHORT, ValueLayout.JAVA_FLOAT, ValueLayout.JAVA_FLOAT, ValueLayout.JAVA_FLOAT, ValueLayout.JAVA_FLOAT));
        this.loopbackSetPeerSpatial3d = optionalDowncall("atom_loopback_set_peer_spatial_3d",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_SHORT, ValueLayout.JAVA_FLOAT, ValueLayout.JAVA_FLOAT, ValueLayout.JAVA_FLOAT, ValueLayout.JAVA_FLOAT, ValueLayout.JAVA_FLOAT, ValueLayout.JAVA_FLOAT));
        this.loopbackRemovePeer = optionalDowncall("atom_loopback_remove_peer",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_SHORT));
        this.loopbackStop = optionalDowncall("atom_loopback_stop",
                FunctionDescriptor.ofVoid(ValueLayout.ADDRESS));

        this.cameraDeviceCount = optionalDowncall("atom_camera_device_count",
                FunctionDescriptor.of(ValueLayout.JAVA_INT));
        this.cameraDeviceName = optionalDowncall("atom_camera_device_name",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));
        this.cameraStart = optionalDowncall("atom_camera_start",
                FunctionDescriptor.of(ValueLayout.ADDRESS, ValueLayout.JAVA_INT, ValueLayout.JAVA_INT, ValueLayout.JAVA_INT));
        this.cameraSetFaceMask = optionalDowncall("atom_camera_set_face_mask",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_BYTE));
        this.cameraPollFrame = optionalDowncall("atom_camera_poll_frame",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG,
                        ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.ADDRESS,
                        ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));
        this.videoEncodeRgba = optionalDowncall("atom_video_encode_rgba",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_INT, ValueLayout.JAVA_INT,
                        ValueLayout.ADDRESS, ValueLayout.JAVA_LONG, ValueLayout.JAVA_LONG, ValueLayout.JAVA_BYTE,
                        ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));
        this.videoEncodeScaledRgba = optionalDowncall("atom_video_encode_scaled_rgba",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_INT, ValueLayout.JAVA_INT,
                        ValueLayout.ADDRESS, ValueLayout.JAVA_LONG, ValueLayout.JAVA_INT, ValueLayout.JAVA_INT,
                        ValueLayout.JAVA_LONG, ValueLayout.JAVA_BYTE, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));
        this.videoDecodeRgba = optionalDowncall("atom_video_decode_rgba",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG,
                        ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));
        this.videoDecodeRgbaForPeer = optionalDowncall("atom_video_decode_rgba_for_peer",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.JAVA_SHORT, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG,
                        ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));
        this.videoDecodeAbgrForPeer = optionalDowncall("atom_video_decode_abgr_for_peer",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.JAVA_SHORT, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG,
                        ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));
        this.audioSmoothAcoustics = optionalDowncall("atom_audio_smooth_acoustics",
                FunctionDescriptor.ofVoid(ValueLayout.JAVA_FLOAT, ValueLayout.JAVA_FLOAT, ValueLayout.JAVA_FLOAT,
                        ValueLayout.JAVA_FLOAT, ValueLayout.JAVA_FLOAT, ValueLayout.ADDRESS, ValueLayout.ADDRESS));
        this.loopbackUpdatePeersBatch = optionalDowncall("atom_loopback_update_peers_batch",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_FLOAT,
                        ValueLayout.JAVA_FLOAT, ValueLayout.JAVA_FLOAT, ValueLayout.JAVA_FLOAT,
                        ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));
        this.videoDecodeYuv420ForPeer = optionalDowncall("atom_video_decode_yuv420_for_peer",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.JAVA_SHORT, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG,
                        ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));
        this.videoRemoveDecoder = optionalDowncall("atom_video_remove_decoder",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.JAVA_SHORT));
        this.cameraRequestKeyframe = optionalDowncall("atom_camera_request_keyframe",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS));
        this.cameraStop = optionalDowncall("atom_camera_stop",
                FunctionDescriptor.ofVoid(ValueLayout.ADDRESS));
        }

        this.sfuStart = downcall("atom_sfu_start",
                FunctionDescriptor.of(ValueLayout.ADDRESS, ValueLayout.JAVA_SHORT));
        this.sfuStartAddr = optionalDowncall("atom_sfu_start_addr",
                FunctionDescriptor.of(ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG, ValueLayout.JAVA_SHORT));
        this.sfuSetLimits = optionalDowncall("atom_sfu_set_limits",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_INT, ValueLayout.JAVA_INT, ValueLayout.JAVA_INT));
        this.sfuSetPeerMuted = optionalDowncall("atom_sfu_set_peer_muted",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_SHORT, ValueLayout.JAVA_BYTE));
        this.sfuSetPeerGroup = optionalDowncall("atom_sfu_set_peer_group",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_SHORT, ValueLayout.JAVA_INT, ValueLayout.JAVA_BYTE));
        this.sfuSetPeerAudioRadius = optionalDowncall("atom_sfu_set_peer_audio_radius",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_SHORT, ValueLayout.JAVA_INT));
        this.sfuPollSpeakingPeers = optionalDowncall("atom_sfu_poll_speaking_peers",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));
        this.sfuRotatePeerKey = optionalDowncall("atom_sfu_rotate_peer_key",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_SHORT, ValueLayout.ADDRESS, ValueLayout.JAVA_BYTE));
        this.sfuLocalPort = downcall("atom_sfu_local_port",
                FunctionDescriptor.of(ValueLayout.JAVA_SHORT, ValueLayout.ADDRESS));
        this.sfuRegisterPeer = downcall("atom_sfu_register_peer",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_SHORT, ValueLayout.ADDRESS, ValueLayout.JAVA_INT));
        this.sfuSetPeerMediaKey = optionalDowncall("atom_sfu_set_peer_media_key",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_SHORT, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.JAVA_BYTE));
        this.sfuRegisterSvcPeer = optionalDowncall("atom_sfu_register_svc_peer",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_SHORT, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.JAVA_BYTE));
        this.sfuUpdatePeerPosition = optionalDowncall("atom_sfu_update_peer_position",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_SHORT, ValueLayout.JAVA_INT, ValueLayout.JAVA_INT, ValueLayout.JAVA_INT, ValueLayout.JAVA_INT));
        this.sfuBroadcastCustomAudio = optionalDowncall("atom_sfu_broadcast_custom_audio",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.ADDRESS,
                        ValueLayout.JAVA_INT, ValueLayout.JAVA_INT, ValueLayout.JAVA_INT, ValueLayout.JAVA_INT,
                        ValueLayout.JAVA_FLOAT, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));
        this.sfuRemovePeer = downcall("atom_sfu_remove_peer",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_SHORT));
        this.sfuStop = downcall("atom_sfu_stop",
                FunctionDescriptor.ofVoid(ValueLayout.ADDRESS));

        this.sessionMgrCreate = optionalDowncall("atom_session_mgr_create",
                FunctionDescriptor.of(ValueLayout.ADDRESS));
        this.sessionMgrDestroy = optionalDowncall("atom_session_mgr_destroy",
                FunctionDescriptor.ofVoid(ValueLayout.ADDRESS));
        this.sessionMgrJoin = optionalDowncall("atom_session_mgr_join",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));
        this.sessionMgrLeave = optionalDowncall("atom_session_mgr_leave",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_SHORT));
        this.sessionMgrToggleBroadcast = optionalDowncall("atom_session_mgr_toggle_broadcast",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_SHORT));
        this.sessionMgrPeerCount = optionalDowncall("atom_session_mgr_peer_count",
                FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS));

        if (serverOnly) {
            this.clientCreate = null;
            this.clientCreateAddr = null;
            this.clientAddPeerKey = null;
            this.clientRemovePeerKey = null;
            this.clientStats = null;
            this.clientSendKeepalive = null;
            this.compatCountSvcVolumes = null;
            this.clientEngineCreate = null;
            this.clientEngineDestroy = null;
            this.clientEngineMarkSpeaking = null;
            this.clientEngineIsSpeaking = null;
            this.clientEngineVideoLodMs = null;
            this.audioHudAnimStep = null;
            this.audioComputeSpatial3d = null;
            this.clientSendVisibility = null;
            this.clientSendAudio = null;
            this.clientSendVideoFrame = null;
            this.clientPollAudio = null;
            this.clientPollVideoFrame = null;
            this.clientIsVideoPaused = null;
            this.clientRequestKeyframe = null;
            this.clientTakeKeyframeRequest = null;
            this.clientTargetVideoMode = null;
            this.clientDestroy = null;
            this.compatCreate = null;
            this.compatSendKeepalive = null;
            this.compatSendAudio = null;
            this.compatPollAudio = null;
            this.compatIsAuthenticated = null;
            this.compatDestroy = null;
        } else {
            this.clientCreate = optionalDowncall("atom_client_create",
                    FunctionDescriptor.of(ValueLayout.ADDRESS, ValueLayout.JAVA_SHORT, ValueLayout.JAVA_SHORT, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.JAVA_INT));
            this.clientCreateAddr = optionalDowncall("atom_client_create_addr",
                    FunctionDescriptor.of(ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG, ValueLayout.JAVA_SHORT, ValueLayout.JAVA_SHORT, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.JAVA_INT));
            this.clientAddPeerKey = optionalDowncall("atom_client_add_peer_key",
                    FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_SHORT, ValueLayout.ADDRESS));
            this.clientRemovePeerKey = optionalDowncall("atom_client_remove_peer_key",
                    FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_SHORT));
            this.clientStats = optionalDowncall("atom_client_stats",
                    FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.ADDRESS));
            this.clientSendKeepalive = optionalDowncall("atom_client_send_keepalive",
                    FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS));

            this.compatCountSvcVolumes = optionalDowncall("atom_compat_count_svc_volumes",
                    FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));
            this.clientEngineCreate = optionalDowncall("atom_client_engine_create",
                    FunctionDescriptor.of(ValueLayout.ADDRESS));
            this.clientEngineDestroy = optionalDowncall("atom_client_engine_destroy",
                    FunctionDescriptor.ofVoid(ValueLayout.ADDRESS));
            this.clientEngineMarkSpeaking = optionalDowncall("atom_client_engine_mark_speaking",
                    FunctionDescriptor.ofVoid(ValueLayout.ADDRESS, ValueLayout.JAVA_SHORT, ValueLayout.JAVA_LONG));
            this.clientEngineIsSpeaking = optionalDowncall("atom_client_engine_is_speaking",
                    FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_SHORT, ValueLayout.JAVA_LONG));
            this.clientEngineVideoLodMs = optionalDowncall("atom_client_engine_video_lod_ms",
                    FunctionDescriptor.of(ValueLayout.JAVA_LONG, ValueLayout.ADDRESS, ValueLayout.JAVA_SHORT, ValueLayout.JAVA_LONG));
            this.audioHudAnimStep = optionalDowncall("atom_audio_hud_anim_step",
                    FunctionDescriptor.ofVoid(ValueLayout.JAVA_FLOAT, ValueLayout.JAVA_FLOAT, ValueLayout.JAVA_FLOAT,
                            ValueLayout.JAVA_LONG, ValueLayout.ADDRESS, ValueLayout.ADDRESS));
            this.audioComputeSpatial3d = optionalDowncall("atom_audio_compute_spatial_3d",
                    FunctionDescriptor.ofVoid(
                            ValueLayout.JAVA_DOUBLE, ValueLayout.JAVA_DOUBLE, ValueLayout.JAVA_DOUBLE,
                            ValueLayout.JAVA_FLOAT, ValueLayout.JAVA_FLOAT,
                            ValueLayout.JAVA_DOUBLE, ValueLayout.JAVA_DOUBLE, ValueLayout.JAVA_DOUBLE,
                            ValueLayout.JAVA_FLOAT, ValueLayout.JAVA_FLOAT, ValueLayout.JAVA_BYTE,
                            ValueLayout.ADDRESS));
            this.clientSendVisibility = optionalDowncall("atom_client_send_visibility",
                    FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_SHORT, ValueLayout.JAVA_SHORT, ValueLayout.JAVA_BYTE, ValueLayout.JAVA_BYTE, ValueLayout.JAVA_INT, ValueLayout.JAVA_INT));
            this.clientSendAudio = optionalDowncall("atom_client_send_audio",
                    FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_BYTE, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));
            this.clientSendVideoFrame = optionalDowncall("atom_client_send_video_frame",
                    FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_BYTE, ValueLayout.JAVA_BYTE, ValueLayout.JAVA_BYTE, ValueLayout.JAVA_BYTE, ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));
            this.clientPollAudio = optionalDowncall("atom_client_poll_audio",
                    FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));
            this.clientPollVideoFrame = optionalDowncall("atom_client_poll_video_frame",
                    FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));
            this.clientIsVideoPaused = optionalDowncall("atom_client_is_video_paused",
                    FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS));
            this.clientRequestKeyframe = optionalDowncall("atom_client_request_keyframe",
                    FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_SHORT));
            this.clientTakeKeyframeRequest = optionalDowncall("atom_client_take_keyframe_request",
                    FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS));
            this.clientTargetVideoMode = optionalDowncall("atom_client_target_video_mode",
                    FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS));
            this.clientDestroy = optionalDowncall("atom_client_destroy",
                    FunctionDescriptor.ofVoid(ValueLayout.ADDRESS));

            this.compatCreate = optionalDowncall("atom_compat_create",
                    FunctionDescriptor.of(ValueLayout.ADDRESS, ValueLayout.JAVA_BYTE, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG, ValueLayout.JAVA_SHORT, ValueLayout.ADDRESS, ValueLayout.ADDRESS));
            this.compatSendKeepalive = optionalDowncall("atom_compat_send_keepalive",
                    FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS));
            this.compatSendAudio = optionalDowncall("atom_compat_send_audio",
                    FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_BYTE, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));
            this.compatPollAudio = optionalDowncall("atom_compat_poll_audio",
                    FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG,
                            ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.ADDRESS));
            this.compatIsAuthenticated = optionalDowncall("atom_compat_is_authenticated",
                    FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.ADDRESS));
            this.compatDestroy = optionalDowncall("atom_compat_destroy",
                    FunctionDescriptor.ofVoid(ValueLayout.ADDRESS));
        }
    }

    private MethodHandle downcall(String name, FunctionDescriptor descriptor) {
        MemorySegment sym = lookup.find(name)
                .orElseThrow(() -> new UnsatisfiedLinkError("Missing native symbol: " + name));
        return linker.downcallHandle(sym, descriptor);
    }

    private MethodHandle optionalDowncall(String name, FunctionDescriptor descriptor) {
        return lookup.find(name).map(sym -> linker.downcallHandle(sym, descriptor)).orElse(null);
    }

    public int protocolVersion() throws Throwable {
        return (int) protocolVersion.invokeExact();
    }

    public int abiVersion() throws Throwable {
        return (int) abiVersion.invokeExact();
    }

    public void verifyAbiVersion() throws Throwable {
        int actual = abiVersion();
        if (actual != EXPECTED_ABI_VERSION) {
            throw new IllegalStateException("Atom native ABI mismatch: expected " + EXPECTED_ABI_VERSION + ", got " + actual);
        }
    }

    public int audioInputDeviceCount() throws Throwable {
        return (int) audioInputDeviceCount.invokeExact();
    }

    public int audioOutputDeviceCount() throws Throwable {
        return (int) audioOutputDeviceCount.invokeExact();
    }

    public String audioInputDeviceName(int index) throws Throwable {
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment buf = arena.allocate(256);
            int n = (int) audioInputDeviceName.invokeExact(index, buf, 256L);
            if (n <= 0) return "Device " + index;
            return new String(buf.asSlice(0, n).toArray(ValueLayout.JAVA_BYTE), java.nio.charset.StandardCharsets.UTF_8);
        }
    }

    public String audioOutputDeviceName(int index) throws Throwable {
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment buf = arena.allocate(256);
            int n = (int) audioOutputDeviceName.invokeExact(index, buf, 256L);
            if (n <= 0) return "Device " + index;
            return new String(buf.asSlice(0, n).toArray(ValueLayout.JAVA_BYTE), java.nio.charset.StandardCharsets.UTF_8);
        }
    }

    public MemorySegment loopbackStart(int inputIdx, int outputIdx) throws Throwable {
        return (MemorySegment) loopbackStart.invokeExact(inputIdx, outputIdx);
    }

    public int loopbackSetParams(MemorySegment handle, float micGain, float masterVol, boolean rnnoise, boolean muted) throws Throwable {
        return (int) loopbackSetParams.invokeExact(handle, micGain, masterVol, (byte) (rnnoise ? 1 : 0), (byte) (muted ? 1 : 0));
    }

    public int loopbackSetOpusMode(MemorySegment handle, boolean enabled) throws Throwable {
        if (loopbackSetOpusMode == null) return 0;
        return (int) loopbackSetOpusMode.invokeExact(handle, (byte) (enabled ? 1 : 0));
    }

    /** Enables local mic monitoring (hear yourself). No-op on older native DLLs. */
    public int loopbackSetMonitor(MemorySegment handle, boolean enabled) throws Throwable {
        if (loopbackSetMonitor == null) return 0;
        return (int) loopbackSetMonitor.invokeExact(handle, (byte) (enabled ? 1 : 0));
    }

    /** Enables Automatic Microphone Gain Control (AGC). No-op on older native DLLs. */
    public int loopbackSetAgc(MemorySegment handle, boolean enabled) throws Throwable {
        if (loopbackSetAgc == null) return 0;
        return (int) loopbackSetAgc.invokeExact(handle, (byte) (enabled ? 1 : 0));
    }

    /** Starts multi-track per-player WAV recording in `dir`. Returns true if started. */
    public boolean loopbackStartRecording(MemorySegment handle, Path dir) {
        if (loopbackStartRecording == null || handle == null || dir == null) return false;
        byte[] bytes = dir.toString().getBytes(java.nio.charset.StandardCharsets.UTF_8);
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment seg = arena.allocate(bytes.length);
            MemorySegment.copy(bytes, 0, seg, ValueLayout.JAVA_BYTE, 0, bytes.length);
            return (int) loopbackStartRecording.invokeExact(handle, seg, (long) bytes.length) == STATUS_OK;
        } catch (Throwable t) {
            return false;
        }
    }

    /** Stops and finalizes multi-track WAV recording. */
    public void loopbackStopRecording(MemorySegment handle) {
        if (loopbackStopRecording == null || handle == null) return;
        try {
            int ignored = (int) loopbackStopRecording.invokeExact(handle);
        } catch (Throwable ignored) {}
    }

    /** Returns true if multi-track WAV recording is active. */
    public boolean loopbackIsRecording(MemorySegment handle) {
        if (loopbackIsRecording == null || handle == null) return false;
        try {
            return (int) loopbackIsRecording.invokeExact(handle) == 1;
        } catch (Throwable t) {
            return false;
        }
    }

    /** Returns the active native video backend ID (0=CompactYUV, 1=OpenH264, 2=Vulkan, 3=VideoToolbox, 4=AV1). */
    public int videoHwBackend() {
        if (videoHwBackend == null) return 0;
        try {
            return (int) videoHwBackend.invokeExact();
        } catch (Throwable t) {
            return 0;
        }
    }

    /** Returns true if this camera's hardware encoder was disabled (CPU fallback active). */
    public boolean videoIsHwDisabled(MemorySegment camHandle) {
        if (videoHwDisabled == null || camHandle == null || camHandle.equals(MemorySegment.NULL)) return false;
        try {
            return (int) videoHwDisabled.invokeExact(camHandle) == 1;
        } catch (Throwable t) {
            return false;
        }
    }

    /** Returns {@code true} if the GPU actually supports hardware AV1 encoding (e.g. RTX 40/50). */
    public boolean videoHwHasAv1Encode() {
        if (videoHwHasAv1Encode == null) return false;
        try {
            return ((int) videoHwHasAv1Encode.invokeExact()) != 0;
        } catch (Throwable t) {
            return false;
        }
    }

    public void videoSetHwEncode(boolean enabled) {
        if (videoSetHwEncode == null) return;
        try {
            videoSetHwEncode.invokeExact((byte) (enabled ? 1 : 0));
        } catch (Throwable ignored) {}
    }

    public void videoSetPreferAv1(boolean enabled) {
        if (videoSetPreferAv1 == null) return;
        try {
            videoSetPreferAv1.invokeExact((byte) (enabled ? 1 : 0));
        } catch (Throwable ignored) {}
    }

    public void videoSetPreferAv1Decode(boolean enabled) {
        if (videoSetPreferAv1Decode == null) return;
        try {
            videoSetPreferAv1Decode.invokeExact((byte) (enabled ? 1 : 0));
        } catch (Throwable ignored) {}
    }

    /** Decodes an In-World screen frame into RGBA8888 bytes for `screenId`. */
    public int screenDecodeRgba(int screenId, MemorySegment data, long dataLen, MemorySegment outW, MemorySegment outH, MemorySegment outRgba, long outCap) {
        if (screenDecodeRgba == null) return STATUS_INTERNAL_PANIC;
        try {
            return (int) screenDecodeRgba.invokeExact(screenId, data, dataLen, outW, outH, outRgba, outCap);
        } catch (Throwable t) {
            return STATUS_INTERNAL_PANIC;
        }
    }

    /** Frees the decoder for an In-World screen. */
    public void screenRemove(int screenId) {
        if (screenRemove == null) return;
        try {
            int ignored = (int) screenRemove.invokeExact(screenId);
        } catch (Throwable ignored) {}
    }

    /**
     * Steps the shared HUD/3D-frame smoothing state in Rust (`out4` = [speak, mute, deafen, speechProb]).
     * Returns false if running with an older native DLL without `atom_ui_poll_state`.
     */
    public boolean uiPollState(MemorySegment handle, float dtSec, float voiceStrength, boolean micMutedOnly, boolean deafened, float[] out4) {
        if (uiPollState == null || out4 == null || out4.length < 4) return false;
        try {
            synchronized (uiStateBuf) {
                int rc = (int) uiPollState.invokeExact(
                        handle == null ? MemorySegment.NULL : handle,
                        dtSec,
                        voiceStrength,
                        (byte) (micMutedOnly ? 1 : 0),
                        (byte) (deafened ? 1 : 0),
                        uiStateBuf
                );
                if (rc != STATUS_OK) return false;
                out4[0] = uiStateBuf.get(ValueLayout.JAVA_FLOAT, 0);
                out4[1] = uiStateBuf.get(ValueLayout.JAVA_FLOAT, 4);
                out4[2] = uiStateBuf.get(ValueLayout.JAVA_FLOAT, 8);
                out4[3] = uiStateBuf.get(ValueLayout.JAVA_FLOAT, 12);
                return true;
            }
        } catch (Throwable t) {
            return false;
        }
    }

    public float loopbackLevel(MemorySegment handle) throws Throwable {
        return (float) loopbackLevel.invokeExact(handle);
    }

    /** Returns smoothed neural speech probability (0..1), or 1.0f if running with an older native DLL. */
    public float loopbackSpeechProb(MemorySegment handle) throws Throwable {
        if (loopbackSpeechProb == null) return 1.0f;
        return (float) loopbackSpeechProb.invokeExact(handle);
    }

    public void loopbackStop(MemorySegment handle) throws Throwable {
        loopbackStop.invokeExact(handle);
    }

    public int cameraDeviceCount() throws Throwable {
        return (int) cameraDeviceCount.invokeExact();
    }

    public String cameraDeviceName(int index) throws Throwable {
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment buf = arena.allocate(256);
            int n = (int) cameraDeviceName.invokeExact(index, buf, 256L);
            if (n <= 0) return "Camera " + index;
            return new String(buf.asSlice(0, n).toArray(ValueLayout.JAVA_BYTE), java.nio.charset.StandardCharsets.UTF_8);
        }
    }

    public MemorySegment cameraStart(int cameraIdx, int targetW, int targetH) throws Throwable {
        return (MemorySegment) cameraStart.invokeExact(cameraIdx, targetW, targetH);
    }

    public int cameraSetFaceMask(MemorySegment handle, boolean enabled) throws Throwable {
        return (int) cameraSetFaceMask.invokeExact(handle, (byte) (enabled ? 1 : 0));
    }

    public int cameraPollFrame(
            MemorySegment handle,
            long lastSeq,
            MemorySegment outW,
            MemorySegment outH,
            MemorySegment outSeq,
            MemorySegment outRgba,
            long outCap
    ) throws Throwable {
        return (int) cameraPollFrame.invokeExact(handle, lastSeq, outW, outH, outSeq, outRgba, outCap);
    }

    public void cameraStop(MemorySegment handle) throws Throwable {
        cameraStop.invokeExact(handle);
    }

    public MemorySegment sfuStart(int bindPort) throws Throwable {
        return (MemorySegment) sfuStart.invokeExact((short) bindPort);
    }

    public MemorySegment sfuStartAddr(String bindAddress, int bindPort) throws Throwable {
        if (sfuStartAddr == null || bindAddress == null || bindAddress.isBlank()) {
            return sfuStart(bindPort);
        }
        byte[] bytes = bindAddress.trim().getBytes(java.nio.charset.StandardCharsets.UTF_8);
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment seg = arena.allocateFrom(ValueLayout.JAVA_BYTE, bytes);
            return (MemorySegment) sfuStartAddr.invokeExact(seg, (long) bytes.length, (short) bindPort);
        }
    }

    public int sfuSetLimits(MemorySegment handle, int maxSpeakers, int maxPlayerKbps, int maxServerMbps) {
        if (sfuSetLimits == null || handle == null || handle.equals(MemorySegment.NULL)) return -1;
        try {
            return (int) sfuSetLimits.invokeExact(handle, maxSpeakers, maxPlayerKbps, maxServerMbps);
        } catch (Throwable t) {
            return -1;
        }
    }

    public int sfuSetPeerMuted(MemorySegment handle, int senderId, boolean muted) {
        if (sfuSetPeerMuted == null || handle == null || handle.equals(MemorySegment.NULL)) return -1;
        try {
            return (int) sfuSetPeerMuted.invokeExact(handle, (short) senderId, (byte) (muted ? 1 : 0));
        } catch (Throwable t) {
            return -1;
        }
    }

    public int sfuSetPeerGroup(MemorySegment handle, int senderId, int groupId, byte groupType) {
        if (sfuSetPeerGroup == null || handle == null || handle.equals(MemorySegment.NULL)) return STATUS_OK;
        try {
            return (int) sfuSetPeerGroup.invokeExact(handle, (short) senderId, groupId, groupType);
        } catch (Throwable t) {
            return STATUS_INTERNAL_PANIC;
        }
    }

    public int sfuSetPeerAudioRadius(MemorySegment handle, int senderId, int radiusMm) {
        if (sfuSetPeerAudioRadius == null || handle == null || handle.equals(MemorySegment.NULL)) return STATUS_OK;
        try {
            return (int) sfuSetPeerAudioRadius.invokeExact(handle, (short) senderId, radiusMm);
        } catch (Throwable t) {
            return STATUS_INTERNAL_PANIC;
        }
    }

    public int[] sfuPollSpeakingPeers(MemorySegment handle, int windowMs) {
        if (sfuPollSpeakingPeers == null || handle == null || handle.equals(MemorySegment.NULL)) {
            return new int[0];
        }
        final int maxIds = 256;
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment buf = arena.allocate(ValueLayout.JAVA_SHORT, maxIds);
            int n = (int) sfuPollSpeakingPeers.invokeExact(handle, windowMs, buf, (long) maxIds);
            if (n <= 0) return new int[0];
            int count = Math.min(n, maxIds);
            int[] out = new int[count];
            for (int i = 0; i < count; i++) {
                out[i] = Short.toUnsignedInt(buf.getAtIndex(ValueLayout.JAVA_SHORT, i));
            }
            return out;
        } catch (Throwable t) {
            return new int[0];
        }
    }

    public int sfuRotatePeerKey(MemorySegment handle, int senderId, byte[] newKey, byte newEpoch) {
        if (sfuRotatePeerKey == null || handle == null || handle.equals(MemorySegment.NULL) || newKey == null || newKey.length < 32) {
            return STATUS_OK;
        }
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment keySeg = arena.allocateFrom(ValueLayout.JAVA_BYTE, newKey);
            return (int) sfuRotatePeerKey.invokeExact(handle, (short) senderId, keySeg, newEpoch);
        } catch (Throwable t) {
            return STATUS_INTERNAL_PANIC;
        }
    }

    public int sfuLocalPort(MemorySegment sfu) throws Throwable {
        return Short.toUnsignedInt((short) sfuLocalPort.invokeExact(sfu));
    }

    public int sfuRegisterPeer(MemorySegment sfu, int senderId, byte[] controlKey, int codecCaps) throws Throwable {
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment keySeg = arena.allocateFrom(ValueLayout.JAVA_BYTE, controlKey);
            return (int) sfuRegisterPeer.invokeExact(sfu, (short) senderId, keySeg, codecCaps);
        }
    }

    public int sfuSetPeerMediaKey(MemorySegment sfu, int senderId, byte[] uuidBytes, byte[] mediaKey, byte keyEpoch) throws Throwable {
        if (sfuSetPeerMediaKey == null) return -1;
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment uSeg = arena.allocateFrom(ValueLayout.JAVA_BYTE, uuidBytes);
            MemorySegment kSeg = arena.allocateFrom(ValueLayout.JAVA_BYTE, mediaKey);
            return (int) sfuSetPeerMediaKey.invokeExact(sfu, (short) senderId, uSeg, kSeg, keyEpoch);
        }
    }

    public int sfuRegisterSvcPeer(MemorySegment sfu, int senderId, byte[] uuidBytes, byte[] secretBytes, byte[] mediaKey, byte keyEpoch) throws Throwable {
        if (sfuRegisterSvcPeer == null) return -1;
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment uSeg = arena.allocateFrom(ValueLayout.JAVA_BYTE, uuidBytes);
            MemorySegment sSeg = arena.allocateFrom(ValueLayout.JAVA_BYTE, secretBytes);
            MemorySegment kSeg = arena.allocateFrom(ValueLayout.JAVA_BYTE, mediaKey);
            return (int) sfuRegisterSvcPeer.invokeExact(sfu, (short) senderId, uSeg, sSeg, kSeg, keyEpoch);
        }
    }

    public int sfuUpdatePeerPosition(MemorySegment handle, int senderId, int xMm, int yMm, int zMm, int dimHash) {
        if (sfuUpdatePeerPosition == null || handle == null || handle.equals(MemorySegment.NULL)) return STATUS_OK;
        try {
            return (int) sfuUpdatePeerPosition.invokeExact(handle, (short) senderId, xMm, yMm, zMm, dimHash);
        } catch (Throwable t) {
            return STATUS_INTERNAL_PANIC;
        }
    }

    public int sfuBroadcastCustomAudio(
            MemorySegment handle, byte[] channelUuidBytes,
            int xMm, int yMm, int zMm, int dimHash, float radiusBlocks, byte[] opusFrame
    ) {
        if (sfuBroadcastCustomAudio == null || handle == null || handle.equals(MemorySegment.NULL)
                || channelUuidBytes == null || channelUuidBytes.length < 16
                || opusFrame == null || opusFrame.length == 0) {
            return 0;
        }
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment uSeg = arena.allocateFrom(ValueLayout.JAVA_BYTE, channelUuidBytes);
            MemorySegment oSeg = arena.allocateFrom(ValueLayout.JAVA_BYTE, opusFrame);
            return (int) sfuBroadcastCustomAudio.invokeExact(
                    handle, uSeg, xMm, yMm, zMm, dimHash, radiusBlocks, oSeg, (long) opusFrame.length);
        } catch (Throwable t) {
            return 0;
        }
    }

    public int loopbackSetFxFlags(MemorySegment handle, int flags) {
        if (loopbackSetFxFlags == null || handle == null || handle.equals(MemorySegment.NULL)) return STATUS_OK;
        try {
            return (int) loopbackSetFxFlags.invokeExact(handle, (byte) flags);
        } catch (Throwable t) {
            return STATUS_INTERNAL_PANIC;
        }
    }

    public int loopbackTriggerSquelch(MemorySegment handle, boolean isEnd) {
        if (loopbackTriggerSquelch == null || handle == null || handle.equals(MemorySegment.NULL)) return STATUS_OK;
        try {
            return (int) loopbackTriggerSquelch.invokeExact(handle, (byte) (isEnd ? 1 : 0));
        } catch (Throwable t) {
            return STATUS_INTERNAL_PANIC;
        }
    }

    public void sfuStop(MemorySegment sfu) throws Throwable {
        sfuStop.invokeExact(sfu);
    }

    public MemorySegment clientCreate(int serverPort, int senderId, byte[] mediaKey, byte[] controlKey, int codecCaps) throws Throwable {
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment mKey = arena.allocateFrom(ValueLayout.JAVA_BYTE, mediaKey);
            MemorySegment cKey = arena.allocateFrom(ValueLayout.JAVA_BYTE, controlKey);
            return (MemorySegment) clientCreate.invokeExact((short) serverPort, (short) senderId, mKey, cKey, codecCaps);
        }
    }

    public int clientAddPeerKey(MemorySegment client, int peerId, byte[] mediaKey) throws Throwable {
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment mKey = arena.allocateFrom(ValueLayout.JAVA_BYTE, mediaKey);
            return (int) clientAddPeerKey.invokeExact(client, (short) peerId, mKey);
        }
    }

    public int clientSendKeepalive(MemorySegment client) throws Throwable {
        return (int) clientSendKeepalive.invokeExact(client);
    }

    public int clientSendVisibility(MemorySegment client, int playerId, int screenPx, int occlusion, int flags) throws Throwable {
        return clientSendVisibility(client, playerId, screenPx, occlusion, flags, 0, 0);
    }

    /** Visibility report including sender distance + own audio cutoff (mm) for server-side fan-out filtering. */
    public int clientSendVisibility(MemorySegment client, int playerId, int screenPx, int occlusion, int flags,
                                    int distanceMm, int maxAudioDistMm) throws Throwable {
        return (int) clientSendVisibility.invokeExact(client, (short) playerId, (short) screenPx, (byte) occlusion, (byte) flags,
                distanceMm, maxAudioDistMm);
    }

    public int clientSendAudio(MemorySegment client, byte mode, byte[] payload) throws Throwable {
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment buf = arena.allocateFrom(ValueLayout.JAVA_BYTE, payload);
            return (int) clientSendAudio.invokeExact(client, mode, buf, (long) payload.length);
        }
    }

    /** Zero-allocation overload sending directly from a reusable off-heap `MemorySegment`. */
    public int clientSendAudio(MemorySegment client, byte mode, MemorySegment payload, int len) throws Throwable {
        return (int) clientSendAudio.invokeExact(client, mode, payload, (long) len);
    }

    public int clientSendVideoFrame(
            MemorySegment client,
            byte codec,
            byte spatialLayer,
            byte temporalLayer,
            boolean isKeyframe,
            int timestampUs,
            byte[] payload
    ) throws Throwable {
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment buf = arena.allocateFrom(ValueLayout.JAVA_BYTE, payload);
            return (int) clientSendVideoFrame.invokeExact(
                    client, codec, spatialLayer, temporalLayer, (byte) (isKeyframe ? 1 : 0),
                    timestampUs, buf, (long) payload.length);
        }
    }

    /** Zero-allocation overload sending video directly from a reusable off-heap `MemorySegment`. */
    public int clientSendVideoFrame(
            MemorySegment client,
            byte codec,
            byte spatialLayer,
            byte temporalLayer,
            boolean isKeyframe,
            int timestampUs,
            MemorySegment payload,
            int len
    ) throws Throwable {
        return (int) clientSendVideoFrame.invokeExact(
                client, codec, spatialLayer, temporalLayer, (byte) (isKeyframe ? 1 : 0),
                timestampUs, payload, (long) len);
    }

    public record PolledAudio(int senderId, byte[] payload) {}
    public record PolledVideo(int senderId, int codec, int timestampUs, byte[] payload) {}

    public PolledAudio clientPollAudio(MemorySegment client, int maxLen) throws Throwable {
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment outSender = arena.allocate(ValueLayout.JAVA_SHORT);
            MemorySegment outBuf = arena.allocate(maxLen);
            int n = (int) clientPollAudio.invokeExact(client, outSender, outBuf, (long) maxLen);
            if (n < 0) {
                throw new IllegalStateException("atom_client_poll_audio failed: " + n);
            }
            if (n == 0) {
                return null;
            }
            int senderId = Short.toUnsignedInt(outSender.get(ValueLayout.JAVA_SHORT, 0));
            return new PolledAudio(senderId, outBuf.asSlice(0, n).toArray(ValueLayout.JAVA_BYTE));
        }
    }

    public PolledVideo clientPollVideoFrame(MemorySegment client, int maxLen) throws Throwable {
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment outSender = arena.allocate(ValueLayout.JAVA_SHORT);
            MemorySegment outCodec = arena.allocate(ValueLayout.JAVA_BYTE);
            MemorySegment outTs = arena.allocate(ValueLayout.JAVA_INT);
            MemorySegment outBuf = arena.allocate(maxLen);
            int n = (int) clientPollVideoFrame.invokeExact(client, outSender, outCodec, outTs, outBuf, (long) maxLen);
            if (n < 0) {
                throw new IllegalStateException("atom_client_poll_video_frame failed: " + n);
            }
            if (n == 0) {
                return null;
            }
            return new PolledVideo(
                    Short.toUnsignedInt(outSender.get(ValueLayout.JAVA_SHORT, 0)),
                    Byte.toUnsignedInt(outCodec.get(ValueLayout.JAVA_BYTE, 0)),
                    outTs.get(ValueLayout.JAVA_INT, 0),
                    outBuf.asSlice(0, n).toArray(ValueLayout.JAVA_BYTE)
            );
        }
    }

    public void clientDestroy(MemorySegment client) throws Throwable {
        clientDestroy.invokeExact(client);
    }

    public int loopbackPollTxAudio(MemorySegment handle, MemorySegment outBuf, long outCap) throws Throwable {
        return (int) loopbackPollTxAudio.invokeExact(handle, outBuf, outCap);
    }

    public int loopbackPushRxAudio(MemorySegment handle, int peerId, byte[] data) throws Throwable {
        return loopbackPushRxAudio(handle, peerId, -1L, data);
    }

    /** Pushes a frame with the sender packet sequence (loss concealment in the native mixer). */
    public int loopbackPushRxAudio(MemorySegment handle, int peerId, long sequence, byte[] data) throws Throwable {
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment buf = arena.allocateFrom(ValueLayout.JAVA_BYTE, data);
            return (int) loopbackPushRxAudio.invokeExact(handle, (short) peerId, sequence, buf, (long) data.length);
        }
    }

    public int loopbackSetPeerSpatial(MemorySegment handle, int peerId, float volume, float pan, float occlusion, float roomSize) throws Throwable {
        return (int) loopbackSetPeerSpatial.invokeExact(handle, (short) peerId, volume, pan, occlusion, roomSize);
    }

    public int loopbackSetPeerSpatial3d(
            MemorySegment handle, int peerId, float volume, float pan,
            float frontDot, float elevDot, float occlusion, float roomSize
    ) throws Throwable {
        if (loopbackSetPeerSpatial3d != null) {
            return (int) loopbackSetPeerSpatial3d.invokeExact(
                    handle, (short) peerId, volume, pan, frontDot, elevDot, occlusion, roomSize);
        }
        return loopbackSetPeerSpatial(handle, peerId, volume, pan, occlusion, roomSize);
    }

    public int loopbackRemovePeer(MemorySegment handle, int peerId) throws Throwable {
        return (int) loopbackRemovePeer.invokeExact(handle, (short) peerId);
    }

    public int videoEncodeRgba(
            MemorySegment camHandle,
            int width,
            int height,
            MemorySegment rgbaBuf,
            long rgbaLen,
            long nowMs,
            boolean vadActive,
            MemorySegment outBuf,
            long outCap
    ) throws Throwable {
        return (int) videoEncodeRgba.invokeExact(
                camHandle, width, height, rgbaBuf, rgbaLen, nowMs,
                (byte) (vadActive ? 1 : 0), outBuf, outCap);
    }

    public int videoEncodeScaledRgba(
            MemorySegment camHandle,
            int srcW,
            int srcH,
            MemorySegment rgbaBuf,
            long rgbaLen,
            int dstW,
            int dstH,
            long nowMs,
            boolean vadActive,
            MemorySegment outBuf,
            long outCap
    ) throws Throwable {
        return (int) videoEncodeScaledRgba.invokeExact(
                camHandle, srcW, srcH, rgbaBuf, rgbaLen, dstW, dstH, nowMs,
                (byte) (vadActive ? 1 : 0), outBuf, outCap);
    }

    public int videoDecodeRgba(
            byte[] encoded,
            MemorySegment outW,
            MemorySegment outH,
            MemorySegment outRgba,
            long outCap
    ) throws Throwable {
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment in = arena.allocateFrom(ValueLayout.JAVA_BYTE, encoded);
            return (int) videoDecodeRgba.invokeExact(in, (long) encoded.length, outW, outH, outRgba, outCap);
        }
    }

    public int videoDecodeAbgrForPeer(
            int senderId,
            byte[] encoded,
            MemorySegment outW,
            MemorySegment outH,
            MemorySegment outAbgr,
            long outCap
    ) throws Throwable {
        if (videoDecodeAbgrForPeer == null) return 0;
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment in = arena.allocateFrom(ValueLayout.JAVA_BYTE, encoded);
            return (int) videoDecodeAbgrForPeer.invokeExact((short) senderId, in, (long) encoded.length, outW, outH, outAbgr, outCap);
        }
    }

    public boolean smoothAcoustics(
            float prevOcc,
            float targetOcc,
            float prevRev,
            float targetRev,
            float dtMs,
            MemorySegment outOcc,
            MemorySegment outRev
    ) {
        if (audioSmoothAcoustics == null) return false;
        try {
            audioSmoothAcoustics.invokeExact(prevOcc, targetOcc, prevRev, targetRev, dtMs, outOcc, outRev);
            return true;
        } catch (Throwable t) {
            return false;
        }
    }

    public int loopbackUpdatePeersBatch(
            MemorySegment handle,
            float lx,
            float ly,
            float lz,
            float yawDeg,
            MemorySegment peersBuf,
            long count
    ) {
        if (loopbackUpdatePeersBatch == null || handle == null || handle.equals(MemorySegment.NULL)) return 0;
        try {
            return (int) loopbackUpdatePeersBatch.invokeExact(handle, lx, ly, lz, yawDeg, peersBuf, count);
        } catch (Throwable t) {
            return 0;
        }
    }

    public int videoDecodeRgbaForPeer(
            int senderId,
            byte[] encoded,
            MemorySegment outW,
            MemorySegment outH,
            MemorySegment outRgba,
            long outCap
    ) throws Throwable {
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment in = arena.allocateFrom(ValueLayout.JAVA_BYTE, encoded);
            return (int) videoDecodeRgbaForPeer.invokeExact((short) senderId, in, (long) encoded.length, outW, outH, outRgba, outCap);
        }
    }

    public int videoDecodeYuv420ForPeer(
            int senderId,
            byte[] encoded,
            MemorySegment outW,
            MemorySegment outH,
            MemorySegment outYuv,
            long outCap
    ) throws Throwable {
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment in = arena.allocateFrom(ValueLayout.JAVA_BYTE, encoded);
            return (int) videoDecodeYuv420ForPeer.invokeExact((short) senderId, in, (long) encoded.length, outW, outH, outYuv, outCap);
        }
    }

    public int videoRemoveDecoder(int senderId) throws Throwable {
        return (int) videoRemoveDecoder.invokeExact((short) senderId);
    }

    public int cameraRequestKeyframe(MemorySegment camHandle) throws Throwable {
        return (int) cameraRequestKeyframe.invokeExact(camHandle);
    }

    public boolean clientIsVideoPaused(MemorySegment client) throws Throwable {
        return (int) clientIsVideoPaused.invokeExact(client) == 1;
    }

    /** Sends a RequestKeyframe (PLI) for the given peer to the SFU. */
    public void clientRequestKeyframeFrom(MemorySegment client, int peerId) throws Throwable {
        if (clientRequestKeyframe == null || client == null || client.equals(MemorySegment.NULL)) return;
        clientRequestKeyframe.invokeExact(client, (short) peerId);
    }

    public boolean clientTakeKeyframeRequest(MemorySegment client) throws Throwable {
        return (int) clientTakeKeyframeRequest.invokeExact(client) == 1;
    }

    public int clientTargetVideoMode(MemorySegment client) throws Throwable {
        int m = (int) clientTargetVideoMode.invokeExact(client);
        return (m == 1 || m == 3) ? m : 2;
    }

    public int sfuRemovePeer(MemorySegment sfu, int senderId) throws Throwable {
        return (int) sfuRemovePeer.invokeExact(sfu, (short) senderId);
    }

    public MemorySegment clientCreateAddr(String host, int serverPort, int senderId, byte[] mediaKey, byte[] controlKey, int codecCaps) throws Throwable {
        byte[] hostBytes = (host == null ? "127.0.0.1" : host).getBytes(java.nio.charset.StandardCharsets.UTF_8);
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment hSeg = arena.allocateFrom(ValueLayout.JAVA_BYTE, hostBytes);
            MemorySegment mKey = arena.allocateFrom(ValueLayout.JAVA_BYTE, mediaKey);
            MemorySegment cKey = arena.allocateFrom(ValueLayout.JAVA_BYTE, controlKey);
            return (MemorySegment) clientCreateAddr.invokeExact(hSeg, (long) hostBytes.length, (short) serverPort, (short) senderId, mKey, cKey, codecCaps);
        }
    }

    public int clientRemovePeerKey(MemorySegment client, int peerId) throws Throwable {
        return (int) clientRemovePeerKey.invokeExact(client, (short) peerId);
    }

    public record ClientStats(int pingMs, float lossPct, int rxKbps, int txKbps, int videoCodec) {}

    public ClientStats clientStats(MemorySegment client) throws Throwable {
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment pPing = arena.allocate(ValueLayout.JAVA_INT);
            MemorySegment pLoss = arena.allocate(ValueLayout.JAVA_FLOAT);
            MemorySegment pRx = arena.allocate(ValueLayout.JAVA_INT);
            MemorySegment pTx = arena.allocate(ValueLayout.JAVA_INT);
            MemorySegment pCodec = arena.allocate(ValueLayout.JAVA_BYTE);
            int rc = (int) clientStats.invokeExact(client, pPing, pLoss, pRx, pTx, pCodec);
            if (rc != STATUS_OK) {
                return new ClientStats(0, 0f, 0, 0, 0);
            }
            return new ClientStats(
                    pPing.get(ValueLayout.JAVA_INT, 0),
                    pLoss.get(ValueLayout.JAVA_FLOAT, 0),
                    pRx.get(ValueLayout.JAVA_INT, 0),
                    pTx.get(ValueLayout.JAVA_INT, 0),
                    Byte.toUnsignedInt(pCodec.get(ValueLayout.JAVA_BYTE, 0))
            );
        }
    }

    public MemorySegment compatCreate(int kind, String host, int port, byte[] playerUuid, byte[] secretUuid) throws Throwable {
        byte[] hostBytes = (host == null ? "127.0.0.1" : host).getBytes(java.nio.charset.StandardCharsets.UTF_8);
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment hSeg = arena.allocateFrom(ValueLayout.JAVA_BYTE, hostBytes);
            MemorySegment pUuid = arena.allocateFrom(ValueLayout.JAVA_BYTE, playerUuid);
            MemorySegment sUuid = arena.allocateFrom(ValueLayout.JAVA_BYTE, secretUuid);
            return (MemorySegment) compatCreate.invokeExact((byte) kind, hSeg, (long) hostBytes.length, (short) port, pUuid, sUuid);
        }
    }

    public int compatSendKeepalive(MemorySegment handle) throws Throwable {
        return (int) compatSendKeepalive.invokeExact(handle);
    }

    public boolean compatIsAuthenticated(MemorySegment handle) throws Throwable {
        return (int) compatIsAuthenticated.invokeExact(handle) == 1;
    }

    public int compatSendAudio(MemorySegment handle, boolean whispering, byte[] payload) throws Throwable {
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment buf = arena.allocateFrom(ValueLayout.JAVA_BYTE, payload);
            return (int) compatSendAudio.invokeExact(handle, (byte) (whispering ? 1 : 0), buf, (long) payload.length);
        }
    }

    /** Zero-allocation overload sending compat audio directly from a reusable off-heap `MemorySegment`. */
    public int compatSendAudio(MemorySegment handle, boolean whispering, MemorySegment payload, int len) throws Throwable {
        return (int) compatSendAudio.invokeExact(handle, (byte) (whispering ? 1 : 0), payload, (long) len);
    }

    public void compatDestroy(MemorySegment handle) throws Throwable {
        compatDestroy.invokeExact(handle);
    }

    /**
     * @param distance maximum hearing radius in blocks (SVC voiceChatDistance / whisperDistance);
     *                 {@code < 0} for group/static sounds played at full volume
     * @param position absolute sender position (SVC LocationSoundPacket), or {@code null}
     */
    public record PolledCompatAudio(byte[] senderUuid, byte[] payload, long sequence,
                                    float distance, boolean whispering, double[] position) {}

    public PolledCompatAudio compatPollAudio(MemorySegment handle, int maxLen) throws Throwable {
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment outUuid = arena.allocate(16);
            MemorySegment outBuf = arena.allocate(maxLen);
            MemorySegment outSeq = arena.allocate(ValueLayout.JAVA_LONG);
            MemorySegment outDist = arena.allocate(ValueLayout.JAVA_FLOAT);
            MemorySegment outWhisper = arena.allocate(ValueLayout.JAVA_BYTE);
            MemorySegment outPos = arena.allocate(24);
            MemorySegment outHasPos = arena.allocate(ValueLayout.JAVA_BYTE);
            int n = (int) compatPollAudio.invokeExact(handle, outUuid, outBuf, (long) maxLen,
                    outSeq, outDist, outWhisper, outPos, outHasPos);
            if (n <= 0) return null;
            double[] pos = outHasPos.get(ValueLayout.JAVA_BYTE, 0) != 0
                    ? outPos.toArray(ValueLayout.JAVA_DOUBLE)
                    : null;
            return new PolledCompatAudio(
                    outUuid.toArray(ValueLayout.JAVA_BYTE),
                    outBuf.asSlice(0, n).toArray(ValueLayout.JAVA_BYTE),
                    outSeq.get(ValueLayout.JAVA_LONG, 0),
                    outDist.get(ValueLayout.JAVA_FLOAT, 0),
                    outWhisper.get(ValueLayout.JAVA_BYTE, 0) != 0,
                    pos
            );
        }
    }

    public MemorySegment sessionMgrCreate() throws Throwable {
        if (sessionMgrCreate == null) return MemorySegment.NULL;
        return (MemorySegment) sessionMgrCreate.invokeExact();
    }

    public void sessionMgrDestroy(MemorySegment handle) throws Throwable {
        if (sessionMgrDestroy == null || handle == null || handle.equals(MemorySegment.NULL)) return;
        sessionMgrDestroy.invokeExact(handle);
    }

    public int sessionMgrJoin(MemorySegment handle, byte[] uuid16, String name) throws Throwable {
        if (sessionMgrJoin == null || handle == null || handle.equals(MemorySegment.NULL)) return 0;
        byte[] nameBytes = (name == null ? "" : name).getBytes(java.nio.charset.StandardCharsets.UTF_8);
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment uSeg = arena.allocateFrom(ValueLayout.JAVA_BYTE, uuid16);
            MemorySegment nSeg = nameBytes.length == 0
                    ? MemorySegment.NULL
                    : arena.allocateFrom(ValueLayout.JAVA_BYTE, nameBytes);
            return (int) sessionMgrJoin.invokeExact(handle, uSeg, nSeg, (long) nameBytes.length);
        }
    }

    public boolean sessionMgrLeave(MemorySegment handle, int senderId) throws Throwable {
        if (sessionMgrLeave == null || handle == null || handle.equals(MemorySegment.NULL)) return false;
        return (int) sessionMgrLeave.invokeExact(handle, (short) senderId) > 0;
    }

    public boolean sessionMgrToggleBroadcast(MemorySegment handle, int senderId) throws Throwable {
        if (sessionMgrToggleBroadcast == null || handle == null || handle.equals(MemorySegment.NULL)) return false;
        return (int) sessionMgrToggleBroadcast.invokeExact(handle, (short) senderId) > 0;
    }

    public int sessionMgrPeerCount(MemorySegment handle) throws Throwable {
        if (sessionMgrPeerCount == null || handle == null || handle.equals(MemorySegment.NULL)) return 0;
        return (int) sessionMgrPeerCount.invokeExact(handle);
    }

    public MemorySegment clientEngineCreate() throws Throwable {
        if (clientEngineCreate == null) return MemorySegment.NULL;
        return (MemorySegment) clientEngineCreate.invokeExact();
    }

    public void clientEngineDestroy(MemorySegment handle) throws Throwable {
        if (clientEngineDestroy == null || handle == null || handle.equals(MemorySegment.NULL)) return;
        clientEngineDestroy.invokeExact(handle);
    }

    public void clientEngineMarkSpeaking(MemorySegment handle, int senderId, long nowMs) throws Throwable {
        if (clientEngineMarkSpeaking == null || handle == null || handle.equals(MemorySegment.NULL)) return;
        clientEngineMarkSpeaking.invokeExact(handle, (short) senderId, nowMs);
    }

    public boolean clientEngineIsSpeaking(MemorySegment handle, int senderId, long nowMs) throws Throwable {
        if (clientEngineIsSpeaking == null || handle == null || handle.equals(MemorySegment.NULL)) return false;
        return (int) clientEngineIsSpeaking.invokeExact(handle, (short) senderId, nowMs) > 0;
    }

    public long clientEngineVideoLodMs(MemorySegment handle, int senderId, long nowMs) throws Throwable {
        if (clientEngineVideoLodMs == null || handle == null || handle.equals(MemorySegment.NULL)) return 500L;
        return (long) clientEngineVideoLodMs.invokeExact(handle, (short) senderId, nowMs);
    }

    public int compatCountSvcVolumes(String propertiesText) throws Throwable {
        if (compatCountSvcVolumes == null || propertiesText == null || propertiesText.isEmpty()) return 0;
        byte[] bytes = propertiesText.getBytes(java.nio.charset.StandardCharsets.UTF_8);
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment seg = arena.allocateFrom(ValueLayout.JAVA_BYTE, bytes);
            return (int) compatCountSvcVolumes.invokeExact(seg, (long) bytes.length);
        }
    }

    public float[] audioHudAnimStep(float prevVu, float targetVu, float dtMs, long timeMs) throws Throwable {
        if (audioHudAnimStep == null) return new float[]{targetVu, 1.0f};
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment outVu = arena.allocate(ValueLayout.JAVA_FLOAT);
            MemorySegment outRec = arena.allocate(ValueLayout.JAVA_FLOAT);
            audioHudAnimStep.invokeExact(prevVu, targetVu, dtMs, timeMs, outVu, outRec);
            return new float[]{outVu.get(ValueLayout.JAVA_FLOAT, 0), outRec.get(ValueLayout.JAVA_FLOAT, 0)};
        }
    }

    /**
     * Calls Rust `atom_audio_compute_spatial_3d` and returns `{volume, pan, frontDot, elevDot, screenPx}`,
     * or {@code null} when the native symbol is unavailable.
     */
    public float[] audioComputeSpatial3d(
            double lx, double ly, double lz,
            float yawDeg, float pitchDeg,
            double tx, double ty, double tz,
            float radius, float attenFactor, boolean inGroup
    ) {
        if (audioComputeSpatial3d == null) return null;
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment out = arena.allocate(20); // 4 x f32 + 1 x i32
            audioComputeSpatial3d.invokeExact(
                    lx, ly, lz, yawDeg, pitchDeg,
                    tx, ty, tz, radius, attenFactor,
                    (byte) (inGroup ? 1 : 0), out
            );
            return new float[]{
                    out.get(ValueLayout.JAVA_FLOAT, 0),
                    out.get(ValueLayout.JAVA_FLOAT, 4),
                    out.get(ValueLayout.JAVA_FLOAT, 8),
                    out.get(ValueLayout.JAVA_FLOAT, 12),
                    (float) out.get(ValueLayout.JAVA_INT, 16)
            };
        } catch (Throwable t) {
            return null;
        }
    }
}
