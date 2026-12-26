package dev.atom.voice.net;

import dev.atom.voice.loader.GitHubModuleManager;

import java.util.Set;

/**
 * Automatically selects the active voice/video backend from server plugin channels.
 * Priority: Atom > Simple Voice Chat (SVC) > Plasmo Voice v2.
 */
public final class ServerProtocolDetector {
    private ServerProtocolDetector() {}

    public static final String CHANNEL_ATOM = "atom:handshake";
    public static final String CHANNEL_SVC = "voicechat:secret";
    public static final String CHANNEL_PLASMO = "plasmo:voice/v2";

    public enum ProtocolKind {
        ATOM(null),
        SVC_COMPAT(GitHubModuleManager.MODULE_COMPAT_SVC),
        PLASMO_COMPAT(GitHubModuleManager.MODULE_COMPAT_PLASMO),
        NONE(null);

        private final String compatModule;

        ProtocolKind(String compatModule) {
            this.compatModule = compatModule;
        }

        /** Optional GitHub Release native module required for this server protocol, or null. */
        public String requiredCompatModule() {
            return compatModule;
        }
    }

    public static ProtocolKind detect(Set<String> serverChannels) {
        if (serverChannels == null || serverChannels.isEmpty()) {
            return ProtocolKind.NONE;
        }
        if (serverChannels.contains(CHANNEL_ATOM)) {
            return ProtocolKind.ATOM;
        }
        if (serverChannels.contains(CHANNEL_SVC)) {
            return ProtocolKind.SVC_COMPAT;
        }
        if (serverChannels.contains(CHANNEL_PLASMO)) {
            return ProtocolKind.PLASMO_COMPAT;
        }
        return ProtocolKind.NONE;
    }
}
