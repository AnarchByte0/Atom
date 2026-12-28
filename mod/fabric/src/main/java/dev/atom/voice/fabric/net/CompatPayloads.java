package dev.atom.voice.fabric.net;

import net.fabricmc.fabric.api.client.networking.v1.ClientPlayNetworking;
import net.fabricmc.fabric.api.networking.v1.PayloadTypeRegistry;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.network.protocol.common.custom.CustomPacketPayload;
import net.minecraft.resources.Identifier;

import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.function.Consumer;

/**
 * Clean-room TCP handshake and group synchronization payloads for connecting directly to
 * Simple Voice Chat (2.6.x) and Plasmo Voice (v2) servers without installing those client mods.
 *
 * Registration is safely skipped if `voicechat` or `plasmovoice` is already loaded
 * to prevent duplicate-channel crashes when coexisting with the original mods.
 */
public final class CompatPayloads {
    private CompatPayloads() {}

    public static final int SVC_COMPAT_VERSION = 20;
    private static boolean svcRegistered = false;
    private static boolean plasmoRegistered = false;

    public static boolean isSvcRegistered() { return svcRegistered; }
    public static boolean isPlasmoRegistered() { return plasmoRegistered; }

    public static boolean canSendSvcRequest() {
        if (!svcRegistered) return false;
        try {
            return ClientPlayNetworking.canSend(SvcRequestSecretPayload.TYPE);
        } catch (Throwable t) {
            return false;
        }
    }

    public static boolean canSendPlasmo() {
        if (!plasmoRegistered) return false;
        try {
            return ClientPlayNetworking.canSend(PlasmoV2Payload.TYPE);
        } catch (Throwable t) {
            return false;
        }
    }

    public static void sendSvcRequestSecret() {
        if (!canSendSvcRequest()) return;
        try {
            ClientPlayNetworking.send(new SvcRequestSecretPayload(SVC_COMPAT_VERSION));
        } catch (Throwable ignored) {}
    }

    public static void sendPlasmoPlayerInfo() {
        if (!canSendPlasmo()) return;
        try {
            // Minimal Plasmo Voice v2 client info handshake frame on `plasmo:voice/v2`
            ClientPlayNetworking.send(new PlasmoV2Payload(new byte[]{0x01, 0x00, 0x02}));
        } catch (Throwable ignored) {}
    }

    public static void sendSvcCreateGroup(String name, String password) {
        sendSvcCreateGroup(name, password, (short) 0);
    }

    public static void sendSvcCreateGroup(String name, String password, short groupType) {
        if (!svcRegistered) return;
        try {
            if (ClientPlayNetworking.canSend(SvcCreateGroupPayload.TYPE)) {
                String pw = (password == null || password.isBlank()) ? null : password;
                ClientPlayNetworking.send(new SvcCreateGroupPayload(name, pw, groupType));
            }
        } catch (Throwable ignored) {}
    }

    public static void sendSvcJoinGroup(UUID groupId, String password) {
        if (!svcRegistered || groupId == null) return;
        try {
            if (ClientPlayNetworking.canSend(SvcJoinGroupPayload.TYPE)) {
                String pw = (password == null || password.isBlank()) ? null : password;
                ClientPlayNetworking.send(new SvcJoinGroupPayload(groupId, pw));
            }
        } catch (Throwable ignored) {}
    }

    public static void sendSvcLeaveGroup() {
        if (!svcRegistered) return;
        try {
            if (ClientPlayNetworking.canSend(SvcLeaveGroupPayload.TYPE)) {
                ClientPlayNetworking.send(new SvcLeaveGroupPayload());
            }
        } catch (Throwable ignored) {}
    }

    public static void register(
            Consumer<SvcSecretPayload> onSvcSecret,
            Consumer<SvcAddGroupPayload> onSvcAddGroup,
            Consumer<SvcRemoveGroupPayload> onSvcRemoveGroup,
            Consumer<SvcJoinedGroupPayload> onSvcJoinedGroup,
            Consumer<List<SvcPlayerState>> onSvcPlayerStates,
            Consumer<PlasmoV2Payload> onPlasmoPacket
    ) {
        register(onSvcSecret, onSvcAddGroup, onSvcRemoveGroup, onSvcJoinedGroup,
                onSvcPlayerStates, onPlasmoPacket, c -> {}, r -> {});
    }

    public static void register(
            Consumer<SvcSecretPayload> onSvcSecret,
            Consumer<SvcAddGroupPayload> onSvcAddGroup,
            Consumer<SvcRemoveGroupPayload> onSvcRemoveGroup,
            Consumer<SvcJoinedGroupPayload> onSvcJoinedGroup,
            Consumer<List<SvcPlayerState>> onSvcPlayerStates,
            Consumer<PlasmoV2Payload> onPlasmoPacket,
            Consumer<SvcAddCategoryPayload> onSvcAddCategory,
            Consumer<SvcRemoveCategoryPayload> onSvcRemoveCategory
    ) {
        FabricLoader loader = FabricLoader.getInstance();

        if (!loader.isModLoaded("voicechat")) {
            try {
                // C2S
                PayloadTypeRegistry.serverboundPlay().register(SvcRequestSecretPayload.TYPE, SvcRequestSecretPayload.CODEC);
                PayloadTypeRegistry.serverboundPlay().register(SvcCreateGroupPayload.TYPE, SvcCreateGroupPayload.CODEC);
                PayloadTypeRegistry.serverboundPlay().register(SvcJoinGroupPayload.TYPE, SvcJoinGroupPayload.CODEC);
                PayloadTypeRegistry.serverboundPlay().register(SvcLeaveGroupPayload.TYPE, SvcLeaveGroupPayload.CODEC);

                // S2C
                PayloadTypeRegistry.clientboundPlay().register(SvcSecretPayload.TYPE, SvcSecretPayload.CODEC);
                PayloadTypeRegistry.clientboundPlay().register(SvcAddGroupPayload.TYPE, SvcAddGroupPayload.CODEC);
                PayloadTypeRegistry.clientboundPlay().register(SvcRemoveGroupPayload.TYPE, SvcRemoveGroupPayload.CODEC);
                PayloadTypeRegistry.clientboundPlay().register(SvcJoinedGroupPayload.TYPE, SvcJoinedGroupPayload.CODEC);
                PayloadTypeRegistry.clientboundPlay().register(SvcPlayerStatePayload.TYPE, SvcPlayerStatePayload.CODEC);
                PayloadTypeRegistry.clientboundPlay().register(SvcPlayerStatesPayload.TYPE, SvcPlayerStatesPayload.CODEC);
                PayloadTypeRegistry.clientboundPlay().register(SvcAddCategoryPayload.TYPE, SvcAddCategoryPayload.CODEC);
                PayloadTypeRegistry.clientboundPlay().register(SvcRemoveCategoryPayload.TYPE, SvcRemoveCategoryPayload.CODEC);

                ClientPlayNetworking.registerGlobalReceiver(SvcSecretPayload.TYPE, (payload, ctx) ->
                        ctx.client().execute(() -> onSvcSecret.accept(payload)));
                ClientPlayNetworking.registerGlobalReceiver(SvcAddGroupPayload.TYPE, (payload, ctx) ->
                        ctx.client().execute(() -> onSvcAddGroup.accept(payload)));
                ClientPlayNetworking.registerGlobalReceiver(SvcRemoveGroupPayload.TYPE, (payload, ctx) ->
                        ctx.client().execute(() -> onSvcRemoveGroup.accept(payload)));
                ClientPlayNetworking.registerGlobalReceiver(SvcJoinedGroupPayload.TYPE, (payload, ctx) ->
                        ctx.client().execute(() -> onSvcJoinedGroup.accept(payload)));
                ClientPlayNetworking.registerGlobalReceiver(SvcPlayerStatePayload.TYPE, (payload, ctx) ->
                        ctx.client().execute(() -> onSvcPlayerStates.accept(List.of(payload.state()))));
                ClientPlayNetworking.registerGlobalReceiver(SvcPlayerStatesPayload.TYPE, (payload, ctx) ->
                        ctx.client().execute(() -> onSvcPlayerStates.accept(payload.states())));
                ClientPlayNetworking.registerGlobalReceiver(SvcAddCategoryPayload.TYPE, (payload, ctx) ->
                        ctx.client().execute(() -> onSvcAddCategory.accept(payload)));
                ClientPlayNetworking.registerGlobalReceiver(SvcRemoveCategoryPayload.TYPE, (payload, ctx) ->
                        ctx.client().execute(() -> onSvcRemoveCategory.accept(payload)));

                svcRegistered = true;
                System.out.println("[Atom] Registered built-in SVC 2.6.x handshake + group + category sync (standalone mode)");
            } catch (Throwable t) {
                svcRegistered = false;
                System.out.println("[Atom] SVC compat handshake skipped: " + t.getMessage());
            }
        }

        if (!loader.isModLoaded("plasmovoice")) {
            try {
                PayloadTypeRegistry.serverboundPlay().register(PlasmoV2Payload.TYPE, PlasmoV2Payload.CODEC);
                PayloadTypeRegistry.clientboundPlay().register(PlasmoV2Payload.TYPE, PlasmoV2Payload.CODEC);
                ClientPlayNetworking.registerGlobalReceiver(PlasmoV2Payload.TYPE, (payload, ctx) ->
                        ctx.client().execute(() -> onPlasmoPacket.accept(payload)));
                plasmoRegistered = true;
                System.out.println("[Atom] Registered built-in Plasmo Voice v2 compat channel (standalone mode)");
            } catch (Throwable t) {
                plasmoRegistered = false;
                System.out.println("[Atom] Plasmo compat channel skipped: " + t.getMessage());
            }
        }
    }

    public record SvcRequestSecretPayload(int compatibilityVersion) implements CustomPacketPayload {
        public static final Type<SvcRequestSecretPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("voicechat", "request_secret"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SvcRequestSecretPayload> CODEC = StreamCodec.of(
                (buf, p) -> buf.writeInt(p.compatibilityVersion),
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

    public record SvcAddGroupPayload(
            UUID id,
            String name,
            boolean hasPassword,
            boolean persistent,
            boolean hidden,
            short groupType
    ) implements CustomPacketPayload {
        public static final Type<SvcAddGroupPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("voicechat", "add_group"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SvcAddGroupPayload> CODEC = StreamCodec.of(
                (buf, p) -> {
                    buf.writeUUID(p.id);
                    buf.writeUtf(p.name == null ? "" : p.name, 512);
                    buf.writeBoolean(p.hasPassword);
                    buf.writeBoolean(p.persistent);
                    buf.writeBoolean(p.hidden);
                    buf.writeShort(p.groupType);
                },
                buf -> new SvcAddGroupPayload(
                        buf.readUUID(),
                        buf.readUtf(512),
                        buf.readBoolean(),
                        buf.readBoolean(),
                        buf.readBoolean(),
                        buf.readShort()
                )
        );

        @Override
        public Type<? extends CustomPacketPayload> type() {
            return TYPE;
        }
    }

    public record SvcRemoveGroupPayload(UUID groupId) implements CustomPacketPayload {
        public static final Type<SvcRemoveGroupPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("voicechat", "remove_group"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SvcRemoveGroupPayload> CODEC = StreamCodec.of(
                (buf, p) -> buf.writeUUID(p.groupId),
                buf -> new SvcRemoveGroupPayload(buf.readUUID())
        );

        @Override
        public Type<? extends CustomPacketPayload> type() {
            return TYPE;
        }
    }

    public record SvcJoinedGroupPayload(UUID groupId, boolean wrongPassword) implements CustomPacketPayload {
        public static final Type<SvcJoinedGroupPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("voicechat", "joined_group"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SvcJoinedGroupPayload> CODEC = StreamCodec.of(
                (buf, p) -> {
                    buf.writeBoolean(p.groupId != null);
                    if (p.groupId != null) buf.writeUUID(p.groupId);
                    buf.writeBoolean(p.wrongPassword);
                },
                buf -> {
                    UUID id = buf.readBoolean() ? buf.readUUID() : null;
                    boolean wrong = buf.readBoolean();
                    return new SvcJoinedGroupPayload(id, wrong);
                }
        );

        @Override
        public Type<? extends CustomPacketPayload> type() {
            return TYPE;
        }
    }

    public record SvcCreateGroupPayload(String name, String password, short groupType) implements CustomPacketPayload {
        public static final Type<SvcCreateGroupPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("voicechat", "create_group"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SvcCreateGroupPayload> CODEC = StreamCodec.of(
                (buf, p) -> {
                    buf.writeUtf(p.name == null ? "" : p.name, 512);
                    buf.writeBoolean(p.password != null);
                    if (p.password != null) buf.writeUtf(p.password, 512);
                    buf.writeShort(p.groupType);
                },
                buf -> {
                    String name = buf.readUtf(512);
                    String pw = buf.readBoolean() ? buf.readUtf(512) : null;
                    short type = buf.readShort();
                    return new SvcCreateGroupPayload(name, pw, type);
                }
        );

        @Override
        public Type<? extends CustomPacketPayload> type() {
            return TYPE;
        }
    }

    public record SvcJoinGroupPayload(UUID groupId, String password) implements CustomPacketPayload {
        public static final Type<SvcJoinGroupPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("voicechat", "set_group"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SvcJoinGroupPayload> CODEC = StreamCodec.of(
                (buf, p) -> {
                    buf.writeUUID(p.groupId);
                    buf.writeBoolean(p.password != null);
                    if (p.password != null) buf.writeUtf(p.password, 512);
                },
                buf -> {
                    UUID id = buf.readUUID();
                    String pw = buf.readBoolean() ? buf.readUtf(512) : null;
                    return new SvcJoinGroupPayload(id, pw);
                }
        );

        @Override
        public Type<? extends CustomPacketPayload> type() {
            return TYPE;
        }
    }

    public record SvcLeaveGroupPayload() implements CustomPacketPayload {
        public static final Type<SvcLeaveGroupPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("voicechat", "leave_group"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SvcLeaveGroupPayload> CODEC = StreamCodec.of(
                (buf, p) -> {},
                buf -> new SvcLeaveGroupPayload()
        );

        @Override
        public Type<? extends CustomPacketPayload> type() {
            return TYPE;
        }
    }

    public record SvcPlayerState(boolean disabled, boolean disconnected, UUID uuid, String name, UUID group) {
        private static final int FLAG_DISABLED = 1 << 2;
        private static final int FLAG_FORCE_DISABLED = 1 << 3;
        private static final int FLAG_DISCONNECTED = 1 << 4;
        private static final int FLAG_HAS_GROUP = 1 << 5;

        public static SvcPlayerState read26(RegistryFriendlyByteBuf buf) {
            boolean disabled = buf.readBoolean();
            boolean disconnected = buf.readBoolean();
            UUID uuid = buf.readUUID();
            String name = buf.readUtf(32767);
            UUID group = buf.readBoolean() ? buf.readUUID() : null;
            return new SvcPlayerState(disabled, disconnected, uuid, name, group);
        }

        public static SvcPlayerState readBitflags(RegistryFriendlyByteBuf buf) {
            byte flags = buf.readByte();
            boolean disabled = (flags & (FLAG_DISABLED | FLAG_FORCE_DISABLED)) != 0;
            boolean disconnected = (flags & FLAG_DISCONNECTED) != 0;
            boolean hasGroup = (flags & FLAG_HAS_GROUP) != 0;
            UUID uuid = buf.readUUID();
            String name = buf.readUtf(256);
            UUID group = hasGroup ? buf.readUUID() : null;
            return new SvcPlayerState(disabled, disconnected, uuid, name, group);
        }

        public static void write(RegistryFriendlyByteBuf buf, SvcPlayerState st) {
            buf.writeBoolean(st.disabled);
            buf.writeBoolean(st.disconnected);
            buf.writeUUID(st.uuid);
            buf.writeUtf(st.name == null ? "" : st.name, 32767);
            buf.writeBoolean(st.group != null);
            if (st.group != null) {
                buf.writeUUID(st.group);
            }
        }
    }

    public record SvcPlayerStatePayload(SvcPlayerState state) implements CustomPacketPayload {
        public static final Type<SvcPlayerStatePayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("voicechat", "state"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SvcPlayerStatePayload> CODEC = StreamCodec.of(
                (buf, p) -> SvcPlayerState.write(buf, p.state),
                buf -> {
                    int start = buf.readerIndex();
                    try {
                        SvcPlayerState st = SvcPlayerState.read26(buf);
                        if (buf.readableBytes() == 0) {
                            return new SvcPlayerStatePayload(st);
                        }
                    } catch (Throwable ignored) {}
                    buf.readerIndex(start);
                    try {
                        SvcPlayerState st = SvcPlayerState.readBitflags(buf);
                        if (buf.readableBytes() == 0) {
                            return new SvcPlayerStatePayload(st);
                        }
                    } catch (Throwable ignored) {}
                    buf.readerIndex(buf.writerIndex());
                    return new SvcPlayerStatePayload(new SvcPlayerState(false, false, null, "", null));
                }
        );

        @Override
        public Type<? extends CustomPacketPayload> type() {
            return TYPE;
        }
    }

    public record SvcPlayerStatesPayload(List<SvcPlayerState> states) implements CustomPacketPayload {
        public static final Type<SvcPlayerStatesPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("voicechat", "states"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SvcPlayerStatesPayload> CODEC = StreamCodec.of(
                (buf, p) -> {
                    buf.writeInt(p.states.size());
                    for (SvcPlayerState st : p.states) {
                        SvcPlayerState.write(buf, st);
                    }
                },
                buf -> {
                    int count = Math.max(0, Math.min(4096, buf.readInt()));
                    int start = buf.readerIndex();
                    try {
                        List<SvcPlayerState> list = new ArrayList<>(count);
                        for (int i = 0; i < count; i++) {
                            list.add(SvcPlayerState.read26(buf));
                        }
                        if (buf.readableBytes() == 0) {
                            return new SvcPlayerStatesPayload(list);
                        }
                    } catch (Throwable ignored) {}
                    buf.readerIndex(start);
                    try {
                        List<SvcPlayerState> list = new ArrayList<>(count);
                        for (int i = 0; i < count; i++) {
                            list.add(SvcPlayerState.readBitflags(buf));
                        }
                        if (buf.readableBytes() == 0) {
                            return new SvcPlayerStatesPayload(list);
                        }
                    } catch (Throwable ignored) {}
                    buf.readerIndex(buf.writerIndex());
                    return new SvcPlayerStatesPayload(List.of());
                }
        );

        @Override
        public Type<? extends CustomPacketPayload> type() {
            return TYPE;
        }
    }

    public record SvcAddCategoryPayload(String id, String name, String description) implements CustomPacketPayload {
        public static final Type<SvcAddCategoryPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("voicechat", "add_category"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SvcAddCategoryPayload> CODEC = StreamCodec.of(
                (buf, p) -> {
                    buf.writeUtf(p.id == null ? "" : p.id, 16);
                    buf.writeUtf(p.name == null ? "" : p.name, 16);
                    boolean hasDesc = p.description != null && !p.description.isEmpty();
                    buf.writeBoolean(hasDesc);
                    if (hasDesc) buf.writeUtf(p.description, 32767);
                    buf.writeBoolean(false); // no icon payload
                },
                buf -> {
                    String id = "";
                    String name = "";
                    String desc = "";
                    try {
                        id = buf.readUtf(16);
                        name = buf.readUtf(16);
                        if (buf.isReadable() && buf.readBoolean()) {
                            desc = buf.readUtf(32767);
                        }
                    } catch (Throwable ignored) {}
                    if (buf.readableBytes() > 0) {
                        buf.skipBytes(buf.readableBytes());
                    }
                    return new SvcAddCategoryPayload(id, name, desc);
                }
        );

        @Override
        public Type<? extends CustomPacketPayload> type() {
            return TYPE;
        }
    }

    public record SvcRemoveCategoryPayload(String id) implements CustomPacketPayload {
        public static final Type<SvcRemoveCategoryPayload> TYPE =
                new Type<>(Identifier.fromNamespaceAndPath("voicechat", "remove_category"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SvcRemoveCategoryPayload> CODEC = StreamCodec.of(
                (buf, p) -> buf.writeUtf(p.id == null ? "" : p.id, 16),
                buf -> {
                    String id = "";
                    try {
                        id = buf.readUtf(16);
                    } catch (Throwable ignored) {}
                    if (buf.readableBytes() > 0) {
                        buf.skipBytes(buf.readableBytes());
                    }
                    return new SvcRemoveCategoryPayload(id);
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
                (buf, p) -> buf.writeBytes(p.raw),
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
