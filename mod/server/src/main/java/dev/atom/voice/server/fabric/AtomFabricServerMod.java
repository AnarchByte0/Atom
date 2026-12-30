package dev.atom.voice.server.fabric;

import com.mojang.brigadier.arguments.DoubleArgumentType;
import com.mojang.brigadier.arguments.StringArgumentType;
import dev.atom.voice.api.AtomPermissionProvider;
import dev.atom.voice.server.AtomServerCommands;
import dev.atom.voice.server.AtomServerSessionManager;
import dev.atom.voice.server.AtomWireCodec;
import dev.atom.voice.server.fabric.AtomFabricServerPayloads.ClientHelloPayload;
import dev.atom.voice.server.fabric.AtomFabricServerPayloads.GroupActionPayload;
import dev.atom.voice.server.fabric.AtomFabricServerPayloads.GroupSyncPayload;
import dev.atom.voice.server.fabric.AtomFabricServerPayloads.PeerKeyPayload;
import dev.atom.voice.server.fabric.AtomFabricServerPayloads.SessionInitPayload;
import dev.atom.voice.server.fabric.AtomFabricServerPayloads.SvcAddGroupPayload;
import dev.atom.voice.server.fabric.AtomFabricServerPayloads.SvcCreateGroupPayload;
import dev.atom.voice.server.fabric.AtomFabricServerPayloads.SvcJoinGroupPayload;
import dev.atom.voice.server.fabric.AtomFabricServerPayloads.SvcJoinedGroupPayload;
import dev.atom.voice.server.fabric.AtomFabricServerPayloads.SvcLeaveGroupPayload;
import dev.atom.voice.server.fabric.AtomFabricServerPayloads.SvcPlayerState;
import dev.atom.voice.server.fabric.AtomFabricServerPayloads.SvcPlayerStatePayload;
import dev.atom.voice.server.fabric.AtomFabricServerPayloads.SvcPlayerStatesPayload;
import dev.atom.voice.server.fabric.AtomFabricServerPayloads.SvcRemoveGroupPayload;
import dev.atom.voice.server.fabric.AtomFabricServerPayloads.SvcRequestSecretPayload;
import dev.atom.voice.server.fabric.AtomFabricServerPayloads.SvcSecretPayload;
import dev.atom.voice.server.fabric.AtomFabricServerPayloads.SvcUpdateStatePayload;
import net.fabricmc.api.ModInitializer;
import net.fabricmc.fabric.api.command.v2.CommandRegistrationCallback;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents;
import net.fabricmc.fabric.api.networking.v1.ServerPlayConnectionEvents;
import net.fabricmc.fabric.api.networking.v1.ServerPlayNetworking;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.commands.Commands;
import net.minecraft.commands.arguments.EntityArgument;
import net.minecraft.network.chat.Component;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerPlayer;

import java.util.UUID;

/**
 * Fabric Server adapter inside the unified `mod/server` universal JAR.
 */
public final class AtomFabricServerMod implements ModInitializer {
    private final AtomServerSessionManager sessions = new AtomServerSessionManager();
    private final java.util.Set<UUID> hornPlayers = java.util.concurrent.ConcurrentHashMap.newKeySet();
    private final java.util.Set<UUID> knownSvcGroups = java.util.concurrent.ConcurrentHashMap.newKeySet();
    private int checkTickCounter = 0;
    private int acousticTickCounter = 0;

    @Override
    public void onInitialize() {
        AtomFabricServerPayloads.register();

        ServerLifecycleEvents.SERVER_STARTED.register(server ->
                sessions.start(FabricLoader.getInstance().getGameDir()));
        ServerLifecycleEvents.SERVER_STOPPED.register(server ->
                sessions.stop());
        ServerPlayConnectionEvents.JOIN.register((handler, sender, server) ->
                sessions.onPlayerJoin(handler.player.getUUID()));
        ServerTickEvents.END_SERVER_TICK.register(server -> {
            if (++acousticTickCounter >= 10) {
                acousticTickCounter = 0;
                boolean needAllPositions = !sessions.listZones().isEmpty() || sessions.hasSvcPeers();
                for (ServerPlayer sp : server.getPlayerList().getPlayers()) {
                    UUID pid = sp.getUUID();
                    boolean holdingHorn = sp.getMainHandItem().is(net.minecraft.world.item.Items.GOAT_HORN)
                            || sp.getOffhandItem().is(net.minecraft.world.item.Items.GOAT_HORN);
                    boolean wasHolding = holdingHorn ? !hornPlayers.add(pid) : hornPlayers.remove(pid);
                    if (needAllPositions || holdingHorn || wasHolding) {
                        int dimHash = sp.level().dimension().toString().hashCode();
                        sessions.updatePlayerPosition(pid, sp.getX(), sp.getY(), sp.getZ(), dimHash, holdingHorn);
                    }
                }
                if (sessions.config().sculkActivation) {
                    for (UUID id : sessions.pollSpeakingPlayers(600)) {
                        ServerPlayer sp = server.getPlayerList().getPlayer(id);
                        if (sp != null && !sp.isShiftKeyDown()) {
                            try {
                                sp.gameEvent(net.minecraft.world.level.gameevent.GameEvent.RESONATE_10);
                            } catch (Throwable ignored) {}
                        }
                    }
                }
            }
            if (++checkTickCounter < 40) return;
            checkTickCounter = 0;
            sessions.tickKeyRotation();
            if (!sessions.config().requireVoiceMod) return;
            for (UUID id : sessions.drainUnverifiedPlayers(10_000L)) {
                ServerPlayer sp = server.getPlayerList().getPlayer(id);
                if (sp != null) {
                    sp.connection.disconnect(Component.literal(sessions.config().kickMessage));
                }
            }
        });

        CommandRegistrationCallback.EVENT.register((dispatcher, registryAccess, environment) -> {
                dispatcher.register(Commands.literal("atom")
                        .then(Commands.literal("invite")
                                .then(Commands.argument("player", EntityArgument.player())
                                        .executes(ctx -> {
                                            ServerPlayer target = EntityArgument.getPlayer(ctx, "player");
                                            return AtomServerCommands.executeInvite(
                                                    sessions, fabricAdapter(ctx.getSource()),
                                                    target.getUUID(), target.getName().getString()) ? 1 : 0;
                                        }))));
                dispatcher.register(Commands.literal("atom")
                        .then(Commands.literal("broadcast")
                                .executes(ctx -> AtomServerCommands.executeBroadcast(
                                        sessions, fabricAdapter(ctx.getSource())) ? 1 : 0)));
                dispatcher.register(Commands.literal("atom")
                        .then(Commands.literal("reload")
                                .executes(ctx -> isAdmin(ctx.getSource()) && AtomServerCommands.executeReload(sessions, fabricAdapter(ctx.getSource())) ? 1 : 0))
                        .then(Commands.literal("status")
                                .executes(ctx -> isAdmin(ctx.getSource()) && AtomServerCommands.executeStatus(sessions, fabricAdapter(ctx.getSource())) ? 1 : 0))
                        .then(Commands.literal("mute")
                                .then(Commands.argument("player", EntityArgument.player())
                                        .executes(ctx -> {
                                            if (!isAdmin(ctx.getSource())) return 0;
                                            ServerPlayer target = EntityArgument.getPlayer(ctx, "player");
                                            return AtomServerCommands.executeMute(
                                                    sessions, fabricAdapter(ctx.getSource()),
                                                    target.getUUID(), target.getName().getString()) ? 1 : 0;
                                        })))
                        .then(Commands.literal("unmute")
                                .then(Commands.argument("player", EntityArgument.player())
                                        .executes(ctx -> {
                                            if (!isAdmin(ctx.getSource())) return 0;
                                            ServerPlayer target = EntityArgument.getPlayer(ctx, "player");
                                            return AtomServerCommands.executeUnmute(
                                                    sessions, fabricAdapter(ctx.getSource()),
                                                    target.getUUID(), target.getName().getString()) ? 1 : 0;
                                        })))
                        .then(Commands.literal("zone")
                                .then(Commands.literal("add")
                                        .then(Commands.argument("name", wordArg())
                                                .then(Commands.argument("radius", doubleArg(4.0, 512.0))
                                                        .executes(ctx -> {
                                                            if (!isAdmin(ctx.getSource())) return 0;
                                                            String name = getStringArg(ctx, "name");
                                                            double radius = getDoubleArg(ctx, "radius");
                                                            var pos = ctx.getSource().getPosition();
                                                            return AtomServerCommands.executeZoneAdd(
                                                                    sessions, fabricAdapter(ctx.getSource()),
                                                                    name, pos.x, pos.y, pos.z, radius) ? 1 : 0;
                                                        }))))
                                .then(Commands.literal("remove")
                                        .then(Commands.argument("name", wordArg())
                                                .executes(ctx -> {
                                                    if (!isAdmin(ctx.getSource())) return 0;
                                                    String name = getStringArg(ctx, "name");
                                                    return AtomServerCommands.executeZoneRemove(
                                                            sessions, fabricAdapter(ctx.getSource()), name) ? 1 : 0;
                                                })))
                                .then(Commands.literal("list")
                                        .executes(ctx -> isAdmin(ctx.getSource()) ? AtomServerCommands.executeZoneList(sessions, fabricAdapter(ctx.getSource())) : 0))));
        });

        ServerPlayNetworking.registerGlobalReceiver(ClientHelloPayload.TYPE, (payload, context) -> {
            ServerPlayer player = context.player();
            MinecraftServer server = context.server();
            server.execute(() -> handleClientHello(server, player, payload));
        });

        if (AtomFabricServerPayloads.isSvcBridgeRegistered()) {
            ServerPlayNetworking.registerGlobalReceiver(SvcRequestSecretPayload.TYPE, (payload, context) -> {
                ServerPlayer player = context.player();
                MinecraftServer server = context.server();
                server.execute(() -> handleSvcRequestSecret(server, player, payload));
            });
            ServerPlayNetworking.registerGlobalReceiver(SvcUpdateStatePayload.TYPE, (payload, context) -> {
                ServerPlayer player = context.player();
                MinecraftServer server = context.server();
                server.execute(() -> {
                    UUID pid = player.getUUID();
                    broadcastSvcState(server,
                            new SvcPlayerState(payload.disabled(), false, pid, player.getName().getString(),
                                    sessions.activeSvcGroupUuidFor(pid)));
                });
            });
            ServerPlayNetworking.registerGlobalReceiver(SvcCreateGroupPayload.TYPE, (payload, context) -> {
                ServerPlayer player = context.player();
                MinecraftServer server = context.server();
                server.execute(() -> {
                    UUID pid = player.getUUID();
                    sessions.onGroupAction(pid, AtomWireCodec.GROUP_OP_CREATE, "", payload.name(), payload.password(), payload.groupType());
                    broadcastGroups(server);
                    UUID svcGid = sessions.activeSvcGroupUuidFor(pid);
                    if (ServerPlayNetworking.canSend(player, SvcJoinedGroupPayload.TYPE)) {
                        ServerPlayNetworking.send(player, new SvcJoinedGroupPayload(svcGid, false));
                    }
                    broadcastSvcState(server, new SvcPlayerState(sessions.isMuted(pid), false, pid, player.getName().getString(), svcGid));
                });
            });
            ServerPlayNetworking.registerGlobalReceiver(SvcJoinGroupPayload.TYPE, (payload, context) -> {
                ServerPlayer player = context.player();
                MinecraftServer server = context.server();
                server.execute(() -> {
                    UUID pid = player.getUUID();
                    String atomGid = sessions.atomGroupIdForSvcUuid(payload.groupId());
                    boolean ok = sessions.onGroupAction(pid, AtomWireCodec.GROUP_OP_JOIN, atomGid == null ? "" : atomGid, "", payload.password(), (short) 0);
                    if (!ok) {
                        if (ServerPlayNetworking.canSend(player, SvcJoinedGroupPayload.TYPE)) {
                            ServerPlayNetworking.send(player, new SvcJoinedGroupPayload(null, true));
                        }
                    } else {
                        broadcastGroups(server);
                        UUID svcGid = sessions.activeSvcGroupUuidFor(pid);
                        if (ServerPlayNetworking.canSend(player, SvcJoinedGroupPayload.TYPE)) {
                            ServerPlayNetworking.send(player, new SvcJoinedGroupPayload(svcGid, false));
                        }
                        broadcastSvcState(server, new SvcPlayerState(sessions.isMuted(pid), false, pid, player.getName().getString(), svcGid));
                    }
                });
            });
            ServerPlayNetworking.registerGlobalReceiver(SvcLeaveGroupPayload.TYPE, (payload, context) -> {
                ServerPlayer player = context.player();
                MinecraftServer server = context.server();
                server.execute(() -> {
                    UUID pid = player.getUUID();
                    sessions.onGroupAction(pid, AtomWireCodec.GROUP_OP_LEAVE, "", "", "", (short) 0);
                    broadcastGroups(server);
                    if (ServerPlayNetworking.canSend(player, SvcJoinedGroupPayload.TYPE)) {
                        ServerPlayNetworking.send(player, new SvcJoinedGroupPayload(null, false));
                    }
                    broadcastSvcState(server, new SvcPlayerState(sessions.isMuted(pid), false, pid, player.getName().getString(), null));
                });
            });
        }

        ServerPlayNetworking.registerGlobalReceiver(GroupActionPayload.TYPE, (payload, context) -> {
            ServerPlayer player = context.player();
            MinecraftServer server = context.server();
            server.execute(() -> {
                boolean ok = sessions.onGroupAction(player.getUUID(), payload.op(), payload.groupId(), payload.name(), payload.password(), payload.groupType());
                if (!ok) {
                    if (ServerPlayNetworking.canSend(player, GroupSyncPayload.TYPE)) {
                        ServerPlayNetworking.send(player, GroupSyncPayload.fromCore(sessions.groupSyncFor(player.getUUID(), true)));
                    }
                } else {
                    broadcastGroups(server);
                    broadcastSvcState(server, new SvcPlayerState(
                            sessions.isMuted(player.getUUID()),
                            false,
                            player.getUUID(),
                            player.getName().getString(),
                            sessions.activeSvcGroupUuidFor(player.getUUID())));
                }
            });
        });

        ServerPlayConnectionEvents.DISCONNECT.register((handler, server) -> {
            UUID uuid = handler.player.getUUID();
            AtomWireCodec.PeerKey bye = sessions.onPlayerDisconnect(uuid, handler.player.getName().getString());
            if (bye != null) {
                PeerKeyPayload pkt = PeerKeyPayload.fromCore(bye);
                for (ServerPlayer p : server.getPlayerList().getPlayers()) {
                    if (!p.getUUID().equals(uuid) && ServerPlayNetworking.canSend(p, PeerKeyPayload.TYPE)) {
                        ServerPlayNetworking.send(p, pkt);
                    }
                }
                if (AtomFabricServerPayloads.isSvcBridgeRegistered()) {
                    broadcastSvcState(server, new SvcPlayerState(false, true, uuid, handler.player.getName().getString(), null));
                }
            }
            broadcastGroups(server);
        });
    }

    private void handleClientHello(MinecraftServer server, ServerPlayer player, ClientHelloPayload hello) {
        if (!sessions.isRunning()) return;
        UUID uuid = player.getUUID();
        var res = sessions.onClientHello(uuid, player.getName().getString(), hello.protocolVersion(), hello.codecCaps());
        if (res == null) return;

        if (ServerPlayNetworking.canSend(player, SessionInitPayload.TYPE)) {
            AtomWireCodec.SessionInit init = res.sessionInit();
            ServerPlayNetworking.send(player, new SessionInitPayload(
                    init.udpHost(), init.udpPort(), init.senderId(),
                    init.mediaKey(), init.controlKey(), init.keyEpoch(),
                    init.maxVoiceDistance(), init.whisperDistance(), init.allowWhisper(),
                    init.allowVideo(), init.maxVideoDistance(), init.maxVideoFps()));
        }
        for (AtomWireCodec.PeerKey other : res.existingPeersForJoiner()) {
            if (ServerPlayNetworking.canSend(player, PeerKeyPayload.TYPE)) {
                ServerPlayNetworking.send(player, PeerKeyPayload.fromCore(other));
            }
        }
        PeerKeyPayload announce = PeerKeyPayload.fromCore(res.announceNewToOthers());
        for (ServerPlayer other : server.getPlayerList().getPlayers()) {
            if (!other.getUUID().equals(uuid) && ServerPlayNetworking.canSend(other, PeerKeyPayload.TYPE)) {
                ServerPlayNetworking.send(other, announce);
            }
        }
        if (ServerPlayNetworking.canSend(player, GroupSyncPayload.TYPE)) {
            ServerPlayNetworking.send(player, GroupSyncPayload.fromCore(res.groupsForJoiner()));
        }
        if (AtomFabricServerPayloads.isSvcBridgeRegistered()) {
            broadcastSvcState(server, new SvcPlayerState(
                    sessions.isMuted(uuid), false, uuid, player.getName().getString(),
                    sessions.activeSvcGroupUuidFor(uuid)));
        }
    }

    private void handleSvcRequestSecret(MinecraftServer server, ServerPlayer player, SvcRequestSecretPayload req) {
        if (!sessions.isRunning()) return;
        UUID uuid = player.getUUID();
        var res = sessions.onSvcRequestSecret(uuid, player.getName().getString(), req.compatibilityVersion());
        if (res == null) return;
        if (ServerPlayNetworking.canSend(player, SvcSecretPayload.TYPE)) {
            ServerPlayNetworking.send(player, new SvcSecretPayload(
                    res.secret(), res.udpPort(), uuid, (byte) 0, 1024,
                    res.maxVoiceDistance(), 1000, sessions.config().allowGroups,
                    res.udpHost() == null ? "" : res.udpHost(), res.allowRecording()));
        }
        if (ServerPlayNetworking.canSend(player, SvcAddGroupPayload.TYPE)) {
            for (AtomWireCodec.GroupEntry g : sessions.snapshotGroups()) {
                UUID svcId = AtomServerSessionManager.svcGroupUuid(g.id());
                knownSvcGroups.add(svcId);
                ServerPlayNetworking.send(player, new SvcAddGroupPayload(
                        svcId, g.name(), g.passwordProtected(), false, false, g.groupType()));
            }
        }
        if (ServerPlayNetworking.canSend(player, SvcPlayerStatesPayload.TYPE)) {
            var snap = sessions.connectedPeersSnapshot();
            var states = new java.util.ArrayList<SvcPlayerState>(snap.size());
            for (var info : snap) {
                states.add(new SvcPlayerState(info.muted(), false, info.uuid(), info.name(),
                        sessions.activeSvcGroupUuidFor(info.uuid())));
            }
            ServerPlayNetworking.send(player, new SvcPlayerStatesPayload(states));
        }
        broadcastSvcState(server, new SvcPlayerState(
                sessions.isMuted(uuid), false, uuid, player.getName().getString(),
                sessions.activeSvcGroupUuidFor(uuid)));
        PeerKeyPayload announce = PeerKeyPayload.fromCore(res.announceToAtomPeers());
        for (ServerPlayer other : server.getPlayerList().getPlayers()) {
            if (!other.getUUID().equals(uuid) && ServerPlayNetworking.canSend(other, PeerKeyPayload.TYPE)) {
                ServerPlayNetworking.send(other, announce);
            }
        }
    }

    private void broadcastSvcState(MinecraftServer server, SvcPlayerState state) {
        if (!AtomFabricServerPayloads.isSvcBridgeRegistered()) return;
        SvcPlayerStatePayload pkt = new SvcPlayerStatePayload(state);
        for (ServerPlayer p : server.getPlayerList().getPlayers()) {
            if (ServerPlayNetworking.canSend(p, SvcPlayerStatePayload.TYPE)) {
                ServerPlayNetworking.send(p, pkt);
            }
        }
    }

    @SuppressWarnings("unchecked")
    private static com.mojang.brigadier.arguments.ArgumentType<String> wordArg() {
        try {
            Class<?> c = Class.forName("net.minecraft.commands.arguments.StringArgument");
            return (com.mojang.brigadier.arguments.ArgumentType<String>) c.getMethod("word").invoke(null);
        } catch (Throwable ignored) {
            return StringArgumentType.word();
        }
    }

    @SuppressWarnings("unchecked")
    private static com.mojang.brigadier.arguments.ArgumentType<Double> doubleArg(double min, double max) {
        try {
            Class<?> c = Class.forName("net.minecraft.commands.arguments.DoubleArgument");
            return (com.mojang.brigadier.arguments.ArgumentType<Double>) c.getMethod("doubleArg", double.class, double.class).invoke(null, min, max);
        } catch (Throwable ignored) {
            return DoubleArgumentType.doubleArg(min, max);
        }
    }

    private static String getStringArg(com.mojang.brigadier.context.CommandContext<?> ctx, String name) {
        try {
            Class<?> c = Class.forName("net.minecraft.commands.arguments.StringArgument");
            return (String) c.getMethod("getString", com.mojang.brigadier.context.CommandContext.class, String.class).invoke(null, ctx, name);
        } catch (Throwable ignored) {
            return StringArgumentType.getString(ctx, name);
        }
    }

    private static double getDoubleArg(com.mojang.brigadier.context.CommandContext<?> ctx, String name) {
        try {
            Class<?> c = Class.forName("net.minecraft.commands.arguments.DoubleArgument");
            return (double) c.getMethod("getDouble", com.mojang.brigadier.context.CommandContext.class, String.class).invoke(null, ctx, name);
        } catch (Throwable ignored) {
            return DoubleArgumentType.getDouble(ctx, name);
        }
    }

    private boolean isAdmin(net.minecraft.commands.CommandSourceStack src) {
        ServerPlayer p = src.getPlayer();
        if (p == null) return true;
        if (src.getServer() != null && src.getServer().getPlayerList().isOp(p.nameAndId())) return true;
        if (sessions.hasPermission(p.getUUID(), AtomPermissionProvider.PERM_ADMIN, false)) return true;
        src.sendFailure(Component.literal("[Atom] No permission."));
        return false;
    }

    private AtomServerCommands.PlatformAdapter fabricAdapter(net.minecraft.commands.CommandSourceStack src) {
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

    private void broadcastGroups(MinecraftServer server) {
        var currentGroups = sessions.snapshotGroups();
        for (ServerPlayer p : server.getPlayerList().getPlayers()) {
            if (ServerPlayNetworking.canSend(p, GroupSyncPayload.TYPE)) {
                ServerPlayNetworking.send(p, GroupSyncPayload.fromCore(sessions.groupSyncFor(p.getUUID())));
            }
        }
        if (!AtomFabricServerPayloads.isSvcBridgeRegistered()) return;
        java.util.Set<UUID> currentIds = new java.util.HashSet<>(currentGroups.size());
        for (AtomWireCodec.GroupEntry g : currentGroups) {
            UUID svcId = AtomServerSessionManager.svcGroupUuid(g.id());
            currentIds.add(svcId);
            if (knownSvcGroups.add(svcId)) {
                SvcAddGroupPayload add = new SvcAddGroupPayload(svcId, g.name(), g.passwordProtected(), false, false, g.groupType());
                for (ServerPlayer p : server.getPlayerList().getPlayers()) {
                    if (ServerPlayNetworking.canSend(p, SvcAddGroupPayload.TYPE)) {
                        ServerPlayNetworking.send(p, add);
                    }
                }
            }
        }
        var it = knownSvcGroups.iterator();
        while (it.hasNext()) {
            UUID oldId = it.next();
            if (!currentIds.contains(oldId)) {
                it.remove();
                SvcRemoveGroupPayload rem = new SvcRemoveGroupPayload(oldId);
                for (ServerPlayer p : server.getPlayerList().getPlayers()) {
                    if (ServerPlayNetworking.canSend(p, SvcRemoveGroupPayload.TYPE)) {
                        ServerPlayNetworking.send(p, rem);
                    }
                }
            }
        }
    }
}
