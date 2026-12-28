package dev.atom.voice.neoforge.net;

import dev.atom.voice.server.AtomWireCodec;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.network.protocol.common.custom.CustomPacketPayload;
import net.minecraft.resources.Identifier;
import net.neoforged.neoforge.network.event.RegisterPayloadHandlersEvent;
import net.neoforged.neoforge.network.handling.IPayloadContext;
import net.neoforged.neoforge.network.registration.PayloadRegistrar;

import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.function.BiConsumer;

/**
 * NeoForge 26.3 `CustomPacketPayload` definitions matching Fabric, Paper, and Velocity byte-for-byte.
 */
public final class AtomNeoForgePayloads {
    private AtomNeoForgePayloads() {}

    public static void register(
            RegisterPayloadHandlersEvent event,
            BiConsumer<ClientHelloPayload, IPayloadContext> onHello,
            BiConsumer<GroupActionPayload, IPayloadContext> onGroupAction,
            BiConsumer<SessionInitPayload, IPayloadContext> onSessionInit,
            BiConsumer<PeerKeyPayload, IPayloadContext> onPeerKey,
            BiConsumer<GroupSyncPayload, IPayloadContext> onGroupSync,
            BiConsumer<SvcSecretPayload, IPayloadContext> onSvcSecret
    ) {
        register(event, onHello, onGroupAction, onSessionInit, onPeerKey, onGroupSync, onSvcSecret, null);
    }

    public static void register(
            RegisterPayloadHandlersEvent event,
            BiConsumer<ClientHelloPayload, IPayloadContext> onHello,
            BiConsumer<GroupActionPayload, IPayloadContext> onGroupAction,
            BiConsumer<SessionInitPayload, IPayloadContext> onSessionInit,
            BiConsumer<PeerKeyPayload, IPayloadContext> onPeerKey,
            BiConsumer<GroupSyncPayload, IPayloadContext> onGroupSync,
            BiConsumer<SvcSecretPayload, IPayloadContext> onSvcSecret,
            BiConsumer<PlasmoV2Payload, IPayloadContext> onPlasmoPacket
    ) {
        PayloadRegistrar registrar = event.registrar("1").optional();
        registrar.playToServer(ClientHelloPayload.TYPE, ClientHelloPayload.CODEC, onHello::accept);
        registrar.playToServer(GroupActionPayload.TYPE, GroupActionPayload.CODEC, onGroupAction::accept);
        registrar.playToClient(SessionInitPayload.TYPE, SessionInitPayload.CODEC, onSessionInit::accept);
        registrar.playToClient(PeerKeyPayload.TYPE, PeerKeyPayload.CODEC, onPeerKey::accept);
        registrar.playToClient(GroupSyncPayload.TYPE, GroupSyncPayload.CODEC, onGroupSync::accept);
        if (!net.neoforged.fml.ModList.get().isLoaded("voicechat") && onSvcSecret != null) {
            registrar.playToServer(SvcRequestSecretPayload.TYPE, SvcRequestSecretPayload.CODEC, (p, c) -> {});
            registrar.playToClient(SvcSecretPayload.TYPE, SvcSecretPayload.CODEC, onSvcSecret::accept);
        }
        if (!net.neoforged.fml.ModList.get().isLoaded("plasmovoice") && onPlasmoPacket != null) {
            registrar.playBidirectional(PlasmoV2Payload.TYPE, PlasmoV2Payload.CODEC, onPlasmoPacket::accept);
        }
    }

    public record ClientHelloPayload(int protocolVersion, int codecCaps) implements CustomPacketPayload {
        public static final Type<ClientHelloPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("atom", "client_hello"));
        public static final StreamCodec<RegistryFriendlyByteBuf, ClientHelloPayload> CODEC = StreamCodec.of(
                (buf, p) -> {
                    buf.writeVarInt(p.protocolVersion());
                    buf.writeInt(p.codecCaps());
                },
                buf -> new ClientHelloPayload(buf.readVarInt(), buf.readInt())
        );

        @Override
        public Type<? extends CustomPacketPayload> type() {
            return TYPE;
        }
    }

    public record SessionInitPayload(
            String udpHost,
            int udpPort,
            int senderId,
            byte[] mediaKey,
            byte[] controlKey,
            byte keyEpoch,
            int maxVoiceDistance,
            int whisperDistance,
            boolean allowWhisper,
            boolean allowVideo,
            int maxVideoDistance,
            int maxVideoFps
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
                        buf.readUtf(),
                        buf.readInt(),
                        Short.toUnsignedInt(buf.readShort()),
                        buf.readByteArray(32),
                        buf.readByteArray(32),
                        buf.readByte(),
                        buf.readInt(),
                        buf.readInt(),
                        buf.readBoolean(),
                        buf.readBoolean(),
                        buf.readInt(),
                        buf.readInt()
                )
        );

        @Override
        public Type<? extends CustomPacketPayload> type() {
            return TYPE;
        }
    }

    public record PeerKeyPayload(
            int peerId,
            UUID playerUuid,
            String playerName,
            byte[] mediaKey,
            byte keyEpoch,
            boolean removed
    ) implements CustomPacketPayload {
        public static final Type<PeerKeyPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("atom", "peer_key"));
        public static final StreamCodec<RegistryFriendlyByteBuf, PeerKeyPayload> CODEC = StreamCodec.of(
                (buf, p) -> {
                    buf.writeShort(p.peerId());
                    buf.writeUUID(p.playerUuid());
                    buf.writeUtf(p.playerName() == null ? "" : p.playerName());
                    buf.writeBoolean(p.removed());
                    if (!p.removed()) {
                        buf.writeByteArray(p.mediaKey());
                        buf.writeByte(p.keyEpoch());
                    }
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

        @Override
        public Type<? extends CustomPacketPayload> type() {
            return TYPE;
        }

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

        @Override
        public Type<? extends CustomPacketPayload> type() {
            return TYPE;
        }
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

        @Override
        public Type<? extends CustomPacketPayload> type() {
            return TYPE;
        }

        public static GroupSyncPayload fromCore(AtomWireCodec.GroupSync sync) {
            List<GroupEntry> list = new ArrayList<>(sync.groups().size());
            for (AtomWireCodec.GroupEntry g : sync.groups()) {
                list.add(new GroupEntry(g.id(), g.name(), g.passwordProtected(), g.memberCount(), g.groupType()));
            }
            return new GroupSyncPayload(list, sync.activeGroupId(), sync.groupsEnabled(), sync.wrongPassword(),
                    sync.activeGroupMembers() == null ? List.of() : sync.activeGroupMembers());
        }
    }

    public record SvcRequestSecretPayload(int compatibilityVersion) implements CustomPacketPayload {
        public static final Type<SvcRequestSecretPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("voicechat", "request_secret"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SvcRequestSecretPayload> CODEC = StreamCodec.of(
                (buf, p) -> buf.writeInt(p.compatibilityVersion()),
                buf -> new SvcRequestSecretPayload(buf.readInt())
        );

        @Override
        public Type<? extends CustomPacketPayload> type() {
            return TYPE;
        }
    }

    public record SvcSecretPayload(
            byte[] secret,
            int serverPort,
            UUID playerUuid,
            byte codec,
            int mtuSize,
            double voiceChatDistance,
            int keepAlive,
            boolean groupsEnabled,
            String voiceHost,
            boolean allowRecording
    ) implements CustomPacketPayload {
        public static final Type<SvcSecretPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("voicechat", "secret"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SvcSecretPayload> CODEC = StreamCodec.of(
                (buf, p) -> {
                    buf.writeBytes(p.secret, 0, 16);
                    buf.writeInt(p.serverPort);
                    buf.writeUUID(p.playerUuid);
                    buf.writeByte(p.codec);
                    buf.writeInt(p.mtuSize);
                    buf.writeDouble(p.voiceChatDistance);
                    buf.writeInt(p.keepAlive);
                    buf.writeBoolean(p.groupsEnabled);
                    buf.writeUtf(p.voiceHost == null ? "" : p.voiceHost, 32767);
                    buf.writeBoolean(p.allowRecording);
                },
                buf -> {
                    byte[] sec = new byte[16];
                    buf.readBytes(sec);
                    int port = buf.readInt();
                    UUID uuid = buf.readUUID();
                    byte codec = buf.readByte();
                    int mtu = buf.readInt();
                    double dist = buf.readDouble();
                    int ka = buf.readInt();
                    boolean groups = buf.readBoolean();
                    String host = buf.readUtf(32767);
                    boolean allowRec = buf.readBoolean();
                    return new SvcSecretPayload(sec, port, uuid, codec, mtu, dist, ka, groups, host, allowRec);
                }
        );

        @Override
        public Type<? extends CustomPacketPayload> type() {
            return TYPE;
        }
    }

    public record PlasmoV2Payload(byte[] raw) implements CustomPacketPayload {
        public static final Type<PlasmoV2Payload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("plasmo", "voice/v2"));
        public static final StreamCodec<RegistryFriendlyByteBuf, PlasmoV2Payload> CODEC = StreamCodec.of(
                (buf, p) -> buf.writeBytes(p.raw() == null ? new byte[0] : p.raw()),
                buf -> {
                    byte[] data = new byte[buf.readableBytes()];
                    buf.readBytes(data);
                    return new PlasmoV2Payload(data);
                }
        );

        @Override
        public Type<? extends CustomPacketPayload> type() {
            return TYPE;
        }
    }
}
