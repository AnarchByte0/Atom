package dev.atom.voice.server.fabric;

import dev.atom.voice.server.AtomWireCodec;
import net.fabricmc.fabric.api.networking.v1.PayloadTypeRegistry;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.network.protocol.common.custom.CustomPacketPayload;
import net.minecraft.resources.Identifier;

import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.concurrent.atomic.AtomicBoolean;

/**
 * Fabric Server `CustomPacketPayload` definitions matching `AtomWireCodec` byte-for-byte.
 */
public final class AtomFabricServerPayloads {
    private static final AtomicBoolean REGISTERED = new AtomicBoolean(false);
    private static volatile boolean svcBridgeRegistered = false;

    private AtomFabricServerPayloads() {}

    public static boolean isSvcBridgeRegistered() {
        return svcBridgeRegistered;
    }

    public static void register() {
        if (!REGISTERED.compareAndSet(false, true)) return;
        PayloadTypeRegistry.serverboundPlay().register(ClientHelloPayload.TYPE, ClientHelloPayload.CODEC);
        PayloadTypeRegistry.clientboundPlay().register(SessionInitPayload.TYPE, SessionInitPayload.CODEC);
        PayloadTypeRegistry.clientboundPlay().register(PeerKeyPayload.TYPE, PeerKeyPayload.CODEC);
        PayloadTypeRegistry.serverboundPlay().register(GroupActionPayload.TYPE, GroupActionPayload.CODEC);
        PayloadTypeRegistry.clientboundPlay().register(GroupSyncPayload.TYPE, GroupSyncPayload.CODEC);
        try {
            PayloadTypeRegistry.serverboundPlay().register(SvcRequestSecretPayload.TYPE, SvcRequestSecretPayload.CODEC);
            PayloadTypeRegistry.clientboundPlay().register(SvcSecretPayload.TYPE, SvcSecretPayload.CODEC);
            PayloadTypeRegistry.clientboundPlay().register(SvcPlayerStatesPayload.TYPE, SvcPlayerStatesPayload.CODEC);
            PayloadTypeRegistry.clientboundPlay().register(SvcPlayerStatePayload.TYPE, SvcPlayerStatePayload.CODEC);
            PayloadTypeRegistry.serverboundPlay().register(SvcUpdateStatePayload.TYPE, SvcUpdateStatePayload.CODEC);
            PayloadTypeRegistry.clientboundPlay().register(SvcAddGroupPayload.TYPE, SvcAddGroupPayload.CODEC);
            PayloadTypeRegistry.clientboundPlay().register(SvcRemoveGroupPayload.TYPE, SvcRemoveGroupPayload.CODEC);
            PayloadTypeRegistry.clientboundPlay().register(SvcJoinedGroupPayload.TYPE, SvcJoinedGroupPayload.CODEC);
            PayloadTypeRegistry.serverboundPlay().register(SvcCreateGroupPayload.TYPE, SvcCreateGroupPayload.CODEC);
            PayloadTypeRegistry.serverboundPlay().register(SvcJoinGroupPayload.TYPE, SvcJoinGroupPayload.CODEC);
            PayloadTypeRegistry.serverboundPlay().register(SvcLeaveGroupPayload.TYPE, SvcLeaveGroupPayload.CODEC);
            svcBridgeRegistered = true;
            System.out.println("[Atom Server] Built-in SVC 2.6.x voice bridge enabled on Atom SFU port (secret + states + groups)");
        } catch (Throwable t) {
            svcBridgeRegistered = false;
            System.out.println("[Atom Server] SVC bridge skipped (channel already registered): " + t.getMessage());
        }
    }

    public record SvcRequestSecretPayload(int compatibilityVersion) implements CustomPacketPayload {
        public static final Type<SvcRequestSecretPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("voicechat", "request_secret"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SvcRequestSecretPayload> CODEC = StreamCodec.of(
                (buf, p) -> buf.writeInt(p.compatibilityVersion()),
                buf -> new SvcRequestSecretPayload(buf.readInt())
        );
        @Override public Type<? extends CustomPacketPayload> type() { return TYPE; }
    }

    public record SvcSecretPayload(
            byte[] secret, int serverPort, UUID playerUuid, byte codec, int mtuSize,
            double voiceChatDistance, int keepAlive, boolean groupsEnabled, String voiceHost, boolean allowRecording
    ) implements CustomPacketPayload {
        public static final Type<SvcSecretPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("voicechat", "secret"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SvcSecretPayload> CODEC = StreamCodec.of(
                (buf, p) -> {
                    buf.writeBytes(p.secret(), 0, 16);
                    buf.writeInt(p.serverPort());
                    buf.writeUUID(p.playerUuid());
                    buf.writeByte(p.codec());
                    buf.writeInt(p.mtuSize());
                    buf.writeDouble(p.voiceChatDistance());
                    buf.writeInt(p.keepAlive());
                    buf.writeBoolean(p.groupsEnabled());
                    buf.writeUtf(p.voiceHost() == null ? "" : p.voiceHost(), 32767);
                    buf.writeBoolean(p.allowRecording());
                },
                buf -> {
                    byte[] sec = new byte[16];
                    buf.readBytes(sec);
                    return new SvcSecretPayload(sec, buf.readInt(), buf.readUUID(), buf.readByte(), buf.readInt(),
                            buf.readDouble(), buf.readInt(), buf.readBoolean(), buf.readUtf(32767), buf.readBoolean());
                }
        );
        @Override public Type<? extends CustomPacketPayload> type() { return TYPE; }
    }

    public record SvcPlayerState(boolean disabled, boolean disconnected, UUID uuid, String name, UUID group) {
        public static void write(RegistryFriendlyByteBuf buf, SvcPlayerState s) {
            buf.writeBoolean(s.disabled());
            buf.writeBoolean(s.disconnected());
            buf.writeUUID(s.uuid());
            buf.writeUtf(s.name() == null ? "" : s.name(), 32767);
            buf.writeBoolean(s.group() != null);
            if (s.group() != null) {
                buf.writeUUID(s.group());
            }
        }

        public static SvcPlayerState read(RegistryFriendlyByteBuf buf) {
            boolean disabled = buf.readBoolean();
            boolean disconnected = buf.readBoolean();
            UUID uuid = buf.readUUID();
            String name = buf.readUtf(32767);
            UUID group = buf.readBoolean() ? buf.readUUID() : null;
            return new SvcPlayerState(disabled, disconnected, uuid, name, group);
        }
    }

    public record SvcPlayerStatesPayload(List<SvcPlayerState> states) implements CustomPacketPayload {
        public static final Type<SvcPlayerStatesPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("voicechat", "states"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SvcPlayerStatesPayload> CODEC = StreamCodec.of(
                (buf, p) -> {
                    buf.writeInt(p.states().size());
                    for (SvcPlayerState s : p.states()) {
                        SvcPlayerState.write(buf, s);
                    }
                },
                buf -> {
                    int n = Math.min(Math.max(0, buf.readInt()), 2048);
                    List<SvcPlayerState> list = new ArrayList<>(n);
                    for (int i = 0; i < n; i++) {
                        list.add(SvcPlayerState.read(buf));
                    }
                    return new SvcPlayerStatesPayload(list);
                }
        );
        @Override public Type<? extends CustomPacketPayload> type() { return TYPE; }
    }

    public record SvcPlayerStatePayload(SvcPlayerState state) implements CustomPacketPayload {
        public static final Type<SvcPlayerStatePayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("voicechat", "state"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SvcPlayerStatePayload> CODEC = StreamCodec.of(
                (buf, p) -> SvcPlayerState.write(buf, p.state()),
                buf -> new SvcPlayerStatePayload(SvcPlayerState.read(buf))
        );
        @Override public Type<? extends CustomPacketPayload> type() { return TYPE; }
    }

    public record SvcUpdateStatePayload(boolean disabled) implements CustomPacketPayload {
        public static final Type<SvcUpdateStatePayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("voicechat", "update_state"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SvcUpdateStatePayload> CODEC = StreamCodec.of(
                (buf, p) -> buf.writeBoolean(p.disabled()),
                buf -> new SvcUpdateStatePayload(buf.readBoolean())
        );
        @Override public Type<? extends CustomPacketPayload> type() { return TYPE; }
    }

    public record SvcAddGroupPayload(UUID id, String name, boolean hasPassword, boolean persistent, boolean hidden, short groupType)
            implements CustomPacketPayload {
        public static final Type<SvcAddGroupPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("voicechat", "add_group"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SvcAddGroupPayload> CODEC = StreamCodec.of(
                (buf, p) -> {
                    buf.writeUUID(p.id());
                    buf.writeUtf(p.name() == null ? "" : p.name(), 512);
                    buf.writeBoolean(p.hasPassword());
                    buf.writeBoolean(p.persistent());
                    buf.writeBoolean(p.hidden());
                    buf.writeShort(p.groupType());
                },
                buf -> new SvcAddGroupPayload(buf.readUUID(), buf.readUtf(512), buf.readBoolean(), buf.readBoolean(), buf.readBoolean(), buf.readShort())
        );
        @Override public Type<? extends CustomPacketPayload> type() { return TYPE; }
    }

    public record SvcRemoveGroupPayload(UUID id) implements CustomPacketPayload {
        public static final Type<SvcRemoveGroupPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("voicechat", "remove_group"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SvcRemoveGroupPayload> CODEC = StreamCodec.of(
                (buf, p) -> buf.writeUUID(p.id()),
                buf -> new SvcRemoveGroupPayload(buf.readUUID())
        );
        @Override public Type<? extends CustomPacketPayload> type() { return TYPE; }
    }

    public record SvcJoinedGroupPayload(UUID groupId, boolean wrongPassword) implements CustomPacketPayload {
        public static final Type<SvcJoinedGroupPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("voicechat", "joined_group"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SvcJoinedGroupPayload> CODEC = StreamCodec.of(
                (buf, p) -> {
                    buf.writeBoolean(p.groupId() != null);
                    if (p.groupId() != null) {
                        buf.writeUUID(p.groupId());
                    }
                    buf.writeBoolean(p.wrongPassword());
                },
                buf -> new SvcJoinedGroupPayload(buf.readBoolean() ? buf.readUUID() : null, buf.readBoolean())
        );
        @Override public Type<? extends CustomPacketPayload> type() { return TYPE; }
    }

    public record SvcCreateGroupPayload(String name, String password, short groupType) implements CustomPacketPayload {
        public static final Type<SvcCreateGroupPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("voicechat", "create_group"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SvcCreateGroupPayload> CODEC = StreamCodec.of(
                (buf, p) -> {
                    buf.writeUtf(p.name() == null ? "" : p.name(), 512);
                    boolean hasPw = p.password() != null && !p.password().isEmpty();
                    buf.writeBoolean(hasPw);
                    if (hasPw) {
                        buf.writeUtf(p.password(), 512);
                    }
                    buf.writeShort(p.groupType());
                },
                buf -> new SvcCreateGroupPayload(buf.readUtf(512), buf.readBoolean() ? buf.readUtf(512) : "", buf.readShort())
        );
        @Override public Type<? extends CustomPacketPayload> type() { return TYPE; }
    }

    public record SvcJoinGroupPayload(UUID groupId, String password) implements CustomPacketPayload {
        public static final Type<SvcJoinGroupPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("voicechat", "set_group"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SvcJoinGroupPayload> CODEC = StreamCodec.of(
                (buf, p) -> {
                    buf.writeUUID(p.groupId());
                    boolean hasPw = p.password() != null && !p.password().isEmpty();
                    buf.writeBoolean(hasPw);
                    if (hasPw) {
                        buf.writeUtf(p.password(), 512);
                    }
                },
                buf -> new SvcJoinGroupPayload(buf.readUUID(), buf.readBoolean() ? buf.readUtf(512) : "")
        );
        @Override public Type<? extends CustomPacketPayload> type() { return TYPE; }
    }

    public record SvcLeaveGroupPayload() implements CustomPacketPayload {
        public static final Type<SvcLeaveGroupPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("voicechat", "leave_group"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SvcLeaveGroupPayload> CODEC = StreamCodec.of(
                (buf, p) -> {},
                buf -> new SvcLeaveGroupPayload()
        );
        @Override public Type<? extends CustomPacketPayload> type() { return TYPE; }
    }

    public record ClientHelloPayload(int protocolVersion, int codecCaps) implements CustomPacketPayload {
        public static final Type<ClientHelloPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("atom", "client_hello"));
        public static final StreamCodec<RegistryFriendlyByteBuf, ClientHelloPayload> CODEC = StreamCodec.of(
                (buf, p) -> { buf.writeVarInt(p.protocolVersion()); buf.writeInt(p.codecCaps()); },
                buf -> new ClientHelloPayload(buf.readVarInt(), buf.readInt())
        );
        @Override public Type<? extends CustomPacketPayload> type() { return TYPE; }
    }

    public record SessionInitPayload(
            String udpHost, int udpPort, int senderId, byte[] mediaKey, byte[] controlKey, byte keyEpoch,
            int maxVoiceDistance, int whisperDistance, boolean allowWhisper,
            boolean allowVideo, int maxVideoDistance, int maxVideoFps
    ) implements CustomPacketPayload {
        public static final Type<SessionInitPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("atom", "session_init"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SessionInitPayload> CODEC = StreamCodec.of(
                (buf, p) -> {
                    buf.writeUtf(p.udpHost() == null ? "" : p.udpHost());
                    buf.writeInt(p.udpPort());
                    buf.writeShort(p.senderId());
                    buf.writeByteArray(p.mediaKey());
                    buf.writeByteArray(p.controlKey());
                    buf.writeByte(p.keyEpoch());
                    buf.writeInt(p.maxVoiceDistance());
                    buf.writeInt(p.whisperDistance());
                    buf.writeBoolean(p.allowWhisper());
                    buf.writeBoolean(p.allowVideo());
                    buf.writeInt(p.maxVideoDistance());
                    buf.writeInt(p.maxVideoFps());
                },
                buf -> new SessionInitPayload(
                        buf.readUtf(), buf.readInt(), Short.toUnsignedInt(buf.readShort()),
                        buf.readByteArray(32), buf.readByteArray(32), buf.readByte(),
                        buf.readInt(), buf.readInt(), buf.readBoolean(),
                        buf.readBoolean(), buf.readInt(), buf.readInt())
        );
        @Override public Type<? extends CustomPacketPayload> type() { return TYPE; }
    }

    public record PeerKeyPayload(
            int peerId, UUID playerUuid, String playerName, byte[] mediaKey, byte keyEpoch, boolean removed
    ) implements CustomPacketPayload {
        public static final Type<PeerKeyPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("atom", "peer_key"));
        public static final StreamCodec<RegistryFriendlyByteBuf, PeerKeyPayload> CODEC = StreamCodec.of(
                (buf, p) -> {
                    buf.writeShort(p.peerId());
                    buf.writeUUID(p.playerUuid());
                    buf.writeUtf(p.playerName() == null ? "" : p.playerName());
                    buf.writeBoolean(p.removed());
                    if (!p.removed()) { buf.writeByteArray(p.mediaKey()); buf.writeByte(p.keyEpoch()); }
                },
                buf -> {
                    int peerId = Short.toUnsignedInt(buf.readShort());
                    UUID uuid = buf.readUUID();
                    String name = buf.readUtf();
                    boolean removed = buf.readBoolean();
                    byte[] key = removed ? new byte[0] : buf.readByteArray(32);
                    byte epoch = removed ? 0 : buf.readByte();
                    return new PeerKeyPayload(peerId, uuid, name, key, epoch, removed);
                }
        );
        @Override public Type<? extends CustomPacketPayload> type() { return TYPE; }
        public static PeerKeyPayload fromCore(AtomWireCodec.PeerKey pk) {
            return new PeerKeyPayload(pk.peerId(), pk.playerUuid(), pk.playerName(), pk.mediaKey(), pk.keyEpoch(), pk.removed());
        }
    }

    public record GroupActionPayload(byte op, String groupId, String name, String password, short groupType) implements CustomPacketPayload {
        public static final Type<GroupActionPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("atom", "group_action"));
        public static final StreamCodec<RegistryFriendlyByteBuf, GroupActionPayload> CODEC = StreamCodec.of(
                (buf, p) -> {
                    buf.writeByte(p.op());
                    buf.writeUtf(p.groupId() == null ? "" : p.groupId());
                    buf.writeUtf(p.name() == null ? "" : p.name());
                    buf.writeUtf(p.password() == null ? "" : p.password());
                    buf.writeShort(p.groupType());
                },
                buf -> new GroupActionPayload(buf.readByte(), buf.readUtf(), buf.readUtf(), buf.readUtf(), buf.readShort())
        );
        @Override public Type<? extends CustomPacketPayload> type() { return TYPE; }
    }

    public record GroupEntry(String id, String name, boolean passwordProtected, int memberCount, short groupType) {}

    public record GroupSyncPayload(
            List<GroupEntry> groups,
            String activeGroupId,
            boolean groupsEnabled,
            boolean wrongPassword,
            List<UUID> activeGroupMembers
    ) implements CustomPacketPayload {
        public static final Type<GroupSyncPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("atom", "group_sync"));
        public static final StreamCodec<RegistryFriendlyByteBuf, GroupSyncPayload> CODEC = StreamCodec.of(
                (buf, p) -> {
                    buf.writeVarInt(p.groups().size());
                    for (GroupEntry g : p.groups()) {
                        buf.writeUtf(g.id());
                        buf.writeUtf(g.name());
                        buf.writeBoolean(g.passwordProtected());
                        buf.writeVarInt(g.memberCount());
                        buf.writeShort(g.groupType());
                    }
                    buf.writeUtf(p.activeGroupId() == null ? "" : p.activeGroupId());
                    buf.writeBoolean(p.groupsEnabled());
                    buf.writeBoolean(p.wrongPassword());
                    List<UUID> members = p.activeGroupMembers() == null ? List.of() : p.activeGroupMembers();
                    buf.writeVarInt(members.size());
                    for (UUID u : members) {
                        buf.writeUUID(u);
                    }
                },
                buf -> {
                    int n = buf.readVarInt();
                    List<GroupEntry> list = new ArrayList<>(Math.min(n, 256));
                    for (int i = 0; i < n; i++) {
                        list.add(new GroupEntry(buf.readUtf(), buf.readUtf(), buf.readBoolean(), buf.readVarInt(), buf.readShort()));
                    }
                    String active = buf.readUtf();
                    boolean enabled = buf.readBoolean();
                    boolean wrongPw = buf.readBoolean();
                    int m = buf.readVarInt();
                    List<UUID> members = new ArrayList<>(Math.min(m, 1024));
                    for (int i = 0; i < m; i++) {
                        members.add(buf.readUUID());
                    }
                    return new GroupSyncPayload(list, active, enabled, wrongPw, members);
                }
        );
        @Override public Type<? extends CustomPacketPayload> type() { return TYPE; }
        public static GroupSyncPayload fromCore(AtomWireCodec.GroupSync sync) {
            List<GroupEntry> list = new ArrayList<>(sync.groups().size());
            for (AtomWireCodec.GroupEntry g : sync.groups()) {
                list.add(new GroupEntry(g.id(), g.name(), g.passwordProtected(), g.memberCount(), g.groupType()));
            }
            return new GroupSyncPayload(list, sync.activeGroupId(), sync.groupsEnabled(), sync.wrongPassword(),
                    sync.activeGroupMembers() == null ? List.of() : sync.activeGroupMembers());
        }
    }
}
