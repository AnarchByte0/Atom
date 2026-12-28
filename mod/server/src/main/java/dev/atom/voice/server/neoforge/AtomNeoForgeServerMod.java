package dev.atom.voice.server.neoforge;

import com.mojang.brigadier.arguments.DoubleArgumentType;
import com.mojang.brigadier.arguments.StringArgumentType;
import dev.atom.voice.api.AtomPermissionProvider;
import dev.atom.voice.server.AtomServerCommands;
import dev.atom.voice.server.AtomServerSessionManager;
import dev.atom.voice.server.AtomWireCodec;
import net.minecraft.commands.Commands;
import net.minecraft.commands.arguments.EntityArgument;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.chat.Component;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.network.protocol.common.custom.CustomPacketPayload;
import net.minecraft.resources.Identifier;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerPlayer;
import net.neoforged.api.distmarker.Dist;
import net.neoforged.bus.api.IEventBus;
import net.neoforged.fml.common.Mod;
import net.neoforged.fml.loading.FMLPaths;
import net.neoforged.neoforge.common.NeoForge;
import net.neoforged.neoforge.event.RegisterCommandsEvent;
import net.neoforged.neoforge.event.entity.player.PlayerEvent;
import net.neoforged.neoforge.event.server.ServerStartedEvent;
import net.neoforged.neoforge.event.server.ServerStoppedEvent;
import net.neoforged.neoforge.event.tick.ServerTickEvent;
import net.neoforged.neoforge.network.PacketDistributor;
import net.neoforged.neoforge.network.event.RegisterPayloadHandlersEvent;
import net.neoforged.neoforge.network.registration.PayloadRegistrar;

import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;

/**
 * NeoForge Server adapter inside the unified `mod/server` universal JAR.
 */
@Mod(value = "atom_server", dist = Dist.DEDICATED_SERVER)
public final class AtomNeoForgeServerMod {
    private final AtomServerSessionManager sessions = new AtomServerSessionManager();
    private int checkTickCounter = 0;

    public AtomNeoForgeServerMod(IEventBus modEventBus) {
        Path serverDir = FMLPaths.GAMEDIR.get();
        modEventBus.addListener(this::registerPayloads);
        NeoForge.EVENT_BUS.addListener((ServerStartedEvent e) -> sessions.start(serverDir));
        NeoForge.EVENT_BUS.addListener((ServerStoppedEvent e) -> sessions.stop());
        NeoForge.EVENT_BUS.addListener(this::onPlayerLogin);
        NeoForge.EVENT_BUS.addListener(this::onPlayerLogout);
        NeoForge.EVENT_BUS.addListener(this::onServerTick);
        NeoForge.EVENT_BUS.addListener(this::onRegisterCommands);
    }

    private void onPlayerLogin(PlayerEvent.PlayerLoggedInEvent event) {
        if (event.getEntity() instanceof ServerPlayer sp) {
            sessions.onPlayerJoin(sp.getUUID());
        }
    }

    private void onServerTick(ServerTickEvent.Post event) {
        if (++checkTickCounter < 40) return;
        checkTickCounter = 0;
        sessions.tickKeyRotation();
        if (!sessions.config().requireVoiceMod) return;
        MinecraftServer server = event.getServer();
        for (UUID id : sessions.drainUnverifiedPlayers(10_000L)) {
            ServerPlayer sp = server.getPlayerList().getPlayer(id);
            if (sp != null) {
                sp.connection.disconnect(Component.literal(sessions.config().kickMessage));
            }
        }
    }

    private void onRegisterCommands(RegisterCommandsEvent event) {
        var dispatcher = event.getDispatcher();
        dispatcher.register(Commands.literal("atom")
                .then(Commands.literal("invite")
                        .then(Commands.argument("player", EntityArgument.player())
                                .executes(ctx -> {
                                    ServerPlayer target = EntityArgument.getPlayer(ctx, "player");
                                    return AtomServerCommands.executeInvite(
                                            sessions, neoAdapter(ctx.getSource()),
                                            target.getUUID(), target.getName().getString()) ? 1 : 0;
                                }))));
        dispatcher.register(Commands.literal("atom")
                .requires(src -> {
                    ServerPlayer player = src.getPlayer();
                    if (player == null) return true;
                    if (src.getServer() != null && src.getServer().getPlayerList().isOp(player.nameAndId())) return true;
                    return sessions.hasPermission(player.getUUID(), AtomPermissionProvider.PERM_ADMIN, false);
                })
                .then(Commands.literal("reload")
                        .executes(ctx -> AtomServerCommands.executeReload(sessions, neoAdapter(ctx.getSource())) ? 1 : 0))
                .then(Commands.literal("status")
                        .executes(ctx -> AtomServerCommands.executeStatus(sessions, neoAdapter(ctx.getSource())) ? 1 : 0))
                .then(Commands.literal("mute")
                        .then(Commands.argument("player", EntityArgument.player())
                                .executes(ctx -> {
                                    ServerPlayer target = EntityArgument.getPlayer(ctx, "player");
                                    return AtomServerCommands.executeMute(
                                            sessions, neoAdapter(ctx.getSource()),
                                            target.getUUID(), target.getName().getString()) ? 1 : 0;
                                })))
                .then(Commands.literal("unmute")
                        .then(Commands.argument("player", EntityArgument.player())
                                .executes(ctx -> {
                                    ServerPlayer target = EntityArgument.getPlayer(ctx, "player");
                                    return AtomServerCommands.executeUnmute(
                                            sessions, neoAdapter(ctx.getSource()),
                                            target.getUUID(), target.getName().getString()) ? 1 : 0;
                                })))
                .then(Commands.literal("zone")
                        .then(Commands.literal("add")
                                .then(Commands.argument("name", StringArgumentType.word())
                                        .then(Commands.argument("radius", DoubleArgumentType.doubleArg(4.0, 512.0))
                                                .executes(ctx -> {
                                                    String name = StringArgumentType.getString(ctx, "name");
                                                    double radius = DoubleArgumentType.getDouble(ctx, "radius");
                                                    var pos = ctx.getSource().getPosition();
                                                    return AtomServerCommands.executeZoneAdd(
                                                            sessions, neoAdapter(ctx.getSource()),
                                                            name, pos.x, pos.y, pos.z, radius) ? 1 : 0;
                                                }))))
                        .then(Commands.literal("remove")
                                .then(Commands.argument("name", StringArgumentType.word())
                                        .executes(ctx -> {
                                            String name = StringArgumentType.getString(ctx, "name");
                                            return AtomServerCommands.executeZoneRemove(
                                                    sessions, neoAdapter(ctx.getSource()), name) ? 1 : 0;
                                        })))
                        .then(Commands.literal("list")
                                .executes(ctx -> AtomServerCommands.executeZoneList(sessions, neoAdapter(ctx.getSource()))))));
    }

    private AtomServerCommands.PlatformAdapter neoAdapter(net.minecraft.commands.CommandSourceStack src) {
        return new AtomServerCommands.PlatformAdapter() {
            @Override public UUID senderUuid() { ServerPlayer p = src.getPlayer(); return p != null ? p.getUUID() : null; }
            @Override public String senderName() { return src.getTextName(); }
            @Override public boolean isAdmin() {
                ServerPlayer p = src.getPlayer();
                if (p == null) return true;
                if (src.getServer() != null && src.getServer().getPlayerList().isOp(p.nameAndId())) return true;
                return sessions.hasPermission(p.getUUID(), AtomPermissionProvider.PERM_ADMIN, false);
            }
            @Override public double[] senderPosition() { var pos = src.getPosition(); return new double[]{pos.x, pos.y, pos.z}; }
            @Override public UUID findOnlinePlayerUuid(String name) {
                ServerPlayer p = src.getServer().getPlayerList().getPlayerByName(name);
                return p != null ? p.getUUID() : null;
            }
            @Override public String findOnlinePlayerName(UUID uuid) {
                ServerPlayer p = src.getServer().getPlayerList().getPlayer(uuid);
                return p != null ? p.getName().getString() : null;
            }
            @Override public void sendFeedback(String message, boolean broadcastToOps) {
                src.sendSuccess(() -> Component.literal(message), broadcastToOps);
            }
            @Override public void sendError(String message) {
                src.sendFailure(Component.literal(message));
            }
            @Override public void sendToPlayer(UUID playerUuid, String message) {
                ServerPlayer p = src.getServer().getPlayerList().getPlayer(playerUuid);
                if (p != null) p.sendSystemMessage(Component.literal(message));
            }
        };
    }

    private void registerPayloads(RegisterPayloadHandlersEvent event) {
        PayloadRegistrar registrar = event.registrar("1").optional();
        registrar.playToServer(ClientHelloPayload.TYPE, ClientHelloPayload.CODEC, (hello, ctx) -> ctx.enqueueWork(() -> {
            if (!(ctx.player() instanceof ServerPlayer sp) || !sessions.isRunning()) return;
            MinecraftServer server = sp.level().getServer();
            UUID uuid = sp.getUUID();
            var res = sessions.onClientHello(uuid, sp.getName().getString(), hello.protocolVersion(), hello.codecCaps());
            if (res == null) return;
            AtomWireCodec.SessionInit init = res.sessionInit();
            PacketDistributor.sendToPlayer(sp, new SessionInitPayload(
                    init.udpHost(), init.udpPort(), init.senderId(),
                    init.mediaKey(), init.controlKey(), init.keyEpoch(),
                    init.maxVoiceDistance(), init.whisperDistance(), init.allowWhisper(),
                    init.allowVideo(), init.maxVideoDistance(), init.maxVideoFps()));
            for (AtomWireCodec.PeerKey other : res.existingPeersForJoiner()) {
                PacketDistributor.sendToPlayer(sp, PeerKeyPayload.fromCore(other));
            }
            PeerKeyPayload announce = PeerKeyPayload.fromCore(res.announceNewToOthers());
            for (ServerPlayer other : server.getPlayerList().getPlayers()) {
                if (!other.getUUID().equals(uuid)) PacketDistributor.sendToPlayer(other, announce);
            }
            PacketDistributor.sendToPlayer(sp, GroupSyncPayload.fromCore(res.groupsForJoiner()));
        }));
        registrar.playToServer(GroupActionPayload.TYPE, GroupActionPayload.CODEC, (action, ctx) -> ctx.enqueueWork(() -> {
            if (!(ctx.player() instanceof ServerPlayer sp)) return;
            boolean ok = sessions.onGroupAction(sp.getUUID(), action.op(), action.groupId(), action.name(), action.password(), action.groupType());
            if (!ok) {
                PacketDistributor.sendToPlayer(sp, GroupSyncPayload.fromCore(sessions.groupSyncFor(sp.getUUID(), true)));
            } else {
                broadcastGroups(sp.level().getServer());
            }
        }));
        registrar.playToClient(SessionInitPayload.TYPE, SessionInitPayload.CODEC, (p, ctx) -> {});
        registrar.playToClient(PeerKeyPayload.TYPE, PeerKeyPayload.CODEC, (p, ctx) -> {});
        registrar.playToClient(GroupSyncPayload.TYPE, GroupSyncPayload.CODEC, (p, ctx) -> {});
    }

    private void onPlayerLogout(PlayerEvent.PlayerLoggedOutEvent event) {
        if (!(event.getEntity() instanceof ServerPlayer sp)) return;
        UUID uuid = sp.getUUID();
        AtomWireCodec.PeerKey bye = sessions.onPlayerDisconnect(uuid, sp.getName().getString());
        if (bye != null) {
            PeerKeyPayload pkt = PeerKeyPayload.fromCore(bye);
            for (ServerPlayer p : sp.level().getServer().getPlayerList().getPlayers()) {
                if (!p.getUUID().equals(uuid)) PacketDistributor.sendToPlayer(p, pkt);
            }
        }
        broadcastGroups(sp.level().getServer());
    }

    private void broadcastGroups(MinecraftServer server) {
        for (ServerPlayer p : server.getPlayerList().getPlayers()) {
            PacketDistributor.sendToPlayer(p, GroupSyncPayload.fromCore(sessions.groupSyncFor(p.getUUID())));
        }
    }

    public record ClientHelloPayload(int protocolVersion, int codecCaps) implements CustomPacketPayload {
        public static final Type<ClientHelloPayload> TYPE = new Type<>(Identifier.fromNamespaceAndPath("atom", "client_hello"));
        public static final StreamCodec<RegistryFriendlyByteBuf, ClientHelloPayload> CODEC = StreamCodec.of(
                (buf, p) -> { buf.writeVarInt(p.protocolVersion()); buf.writeInt(p.codecCaps()); },
                buf -> new ClientHelloPayload(buf.readVarInt(), buf.readInt()));
        @Override public Type<? extends CustomPacketPayload> type() { return TYPE; }
    }

    public record SessionInitPayload(
            String udpHost, int udpPort, int senderId, byte[] mediaKey, byte[] controlKey, byte keyEpoch,
            int maxVoiceDistance, int whisperDistance, boolean allowWhisper,
            boolean allowVideo, int maxVideoDistance, int maxVideoFps
    ) implements CustomPacketPayload {
        public static final Type<SessionInitPayload> TYPE = new Type<>(Identifier.fromNamespaceAndPath("atom", "session_init"));
        public static final StreamCodec<RegistryFriendlyByteBuf, SessionInitPayload> CODEC = StreamCodec.of(
                (buf, p) -> { buf.writeUtf(p.udpHost() == null ? "" : p.udpHost()); buf.writeInt(p.udpPort()); buf.writeShort(p.senderId()); buf.writeByteArray(p.mediaKey()); buf.writeByteArray(p.controlKey()); buf.writeByte(p.keyEpoch()); buf.writeInt(p.maxVoiceDistance()); buf.writeInt(p.whisperDistance()); buf.writeBoolean(p.allowWhisper()); buf.writeBoolean(p.allowVideo()); buf.writeInt(p.maxVideoDistance()); buf.writeInt(p.maxVideoFps()); },
                buf -> new SessionInitPayload(buf.readUtf(), buf.readInt(), Short.toUnsignedInt(buf.readShort()), buf.readByteArray(32), buf.readByteArray(32), buf.readByte(), buf.readInt(), buf.readInt(), buf.readBoolean(), buf.readBoolean(), buf.readInt(), buf.readInt()));
        @Override public Type<? extends CustomPacketPayload> type() { return TYPE; }
    }

    public record PeerKeyPayload(int peerId, UUID playerUuid, String playerName, byte[] mediaKey, byte keyEpoch, boolean removed) implements CustomPacketPayload {
        public static final Type<PeerKeyPayload> TYPE = new Type<>(Identifier.fromNamespaceAndPath("atom", "peer_key"));
        public static final StreamCodec<RegistryFriendlyByteBuf, PeerKeyPayload> CODEC = StreamCodec.of(
                (buf, p) -> { buf.writeShort(p.peerId()); buf.writeUUID(p.playerUuid()); buf.writeUtf(p.playerName() == null ? "" : p.playerName()); buf.writeBoolean(p.removed()); if (!p.removed()) { buf.writeByteArray(p.mediaKey()); buf.writeByte(p.keyEpoch()); } },
                buf -> { int id = Short.toUnsignedInt(buf.readShort()); UUID u = buf.readUUID(); String n = buf.readUtf(); boolean r = buf.readBoolean(); return new PeerKeyPayload(id, u, n, r ? new byte[0] : buf.readByteArray(32), r ? 0 : buf.readByte(), r); });
        @Override public Type<? extends CustomPacketPayload> type() { return TYPE; }
        public static PeerKeyPayload fromCore(AtomWireCodec.PeerKey pk) {
            return new PeerKeyPayload(pk.peerId(), pk.playerUuid(), pk.playerName(), pk.mediaKey(), pk.keyEpoch(), pk.removed());
        }
    }

    public record GroupActionPayload(byte op, String groupId, String name, String password, short groupType) implements CustomPacketPayload {
        public static final Type<GroupActionPayload> TYPE = new Type<>(Identifier.fromNamespaceAndPath("atom", "group_action"));
        public static final StreamCodec<RegistryFriendlyByteBuf, GroupActionPayload> CODEC = StreamCodec.of(
                (buf, p) -> { buf.writeByte(p.op()); buf.writeUtf(p.groupId() == null ? "" : p.groupId()); buf.writeUtf(p.name() == null ? "" : p.name()); buf.writeUtf(p.password() == null ? "" : p.password()); buf.writeShort(p.groupType()); },
                buf -> new GroupActionPayload(buf.readByte(), buf.readUtf(), buf.readUtf(), buf.readUtf(), buf.readShort()));
        @Override public Type<? extends CustomPacketPayload> type() { return TYPE; }
    }

    public record GroupEntry(String id, String name, boolean passwordProtected, int memberCount, short groupType) {}

    public record GroupSyncPayload(List<GroupEntry> groups, String activeGroupId, boolean groupsEnabled, boolean wrongPassword, List<UUID> activeGroupMembers) implements CustomPacketPayload {
        public static final Type<GroupSyncPayload> TYPE = new Type<>(Identifier.fromNamespaceAndPath("atom", "group_sync"));
        public static final StreamCodec<RegistryFriendlyByteBuf, GroupSyncPayload> CODEC = StreamCodec.of(
                (buf, p) -> { buf.writeVarInt(p.groups().size()); for (GroupEntry g : p.groups()) { buf.writeUtf(g.id()); buf.writeUtf(g.name()); buf.writeBoolean(g.passwordProtected()); buf.writeVarInt(g.memberCount()); buf.writeShort(g.groupType()); } buf.writeUtf(p.activeGroupId() == null ? "" : p.activeGroupId()); buf.writeBoolean(p.groupsEnabled()); buf.writeBoolean(p.wrongPassword()); List<UUID> m = p.activeGroupMembers() == null ? List.of() : p.activeGroupMembers(); buf.writeVarInt(m.size()); for (UUID u : m) buf.writeUUID(u); },
                buf -> { int n = buf.readVarInt(); List<GroupEntry> list = new ArrayList<>(Math.min(n, 256)); for (int i = 0; i < n; i++) list.add(new GroupEntry(buf.readUtf(), buf.readUtf(), buf.readBoolean(), buf.readVarInt(), buf.readShort())); String active = buf.readUtf(); boolean en = buf.readBoolean(); boolean wp = buf.readBoolean(); int mc = buf.readVarInt(); List<UUID> m = new ArrayList<>(Math.min(mc, 1024)); for (int i = 0; i < mc; i++) m.add(buf.readUUID()); return new GroupSyncPayload(list, active, en, wp, m); });
        @Override public Type<? extends CustomPacketPayload> type() { return TYPE; }
        public static GroupSyncPayload fromCore(AtomWireCodec.GroupSync sync) {
            List<GroupEntry> list = new ArrayList<>(sync.groups().size());
            for (AtomWireCodec.GroupEntry g : sync.groups()) list.add(new GroupEntry(g.id(), g.name(), g.passwordProtected(), g.memberCount(), g.groupType()));
            return new GroupSyncPayload(list, sync.activeGroupId(), sync.groupsEnabled(), sync.wrongPassword(),
                    sync.activeGroupMembers() == null ? List.of() : sync.activeGroupMembers());
        }
    }
}
