package dev.atom.voice.server.fabric;

import com.mojang.brigadier.arguments.DoubleArgumentType;
import com.mojang.brigadier.arguments.StringArgumentType;
import dev.atom.voice.api.AtomPermissionProvider;
import dev.atom.voice.server.AtomServerSessionManager;
import dev.atom.voice.server.AtomWireCodec;
import dev.atom.voice.server.fabric.AtomFabricServerPayloads.ClientHelloPayload;
import dev.atom.voice.server.fabric.AtomFabricServerPayloads.GroupActionPayload;
import dev.atom.voice.server.fabric.AtomFabricServerPayloads.GroupSyncPayload;
import dev.atom.voice.server.fabric.AtomFabricServerPayloads.PeerKeyPayload;
import dev.atom.voice.server.fabric.AtomFabricServerPayloads.SessionInitPayload;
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
    private int checkTickCounter = 0;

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
                                            ServerPlayer sender = ctx.getSource().getPlayer();
                                            ServerPlayer target = EntityArgument.getPlayer(ctx, "player");
                                            if (sender == null) return 0;
                                            String groupName = sessions.activeGroupNameFor(sender.getUUID());
                                            if (groupName == null) {
                                                ctx.getSource().sendFailure(Component.literal("[Atom] You are not in a voice group."));
                                                return 0;
                                            }
                                            target.sendSystemMessage(Component.literal(
                                                    "[Atom] " + sender.getName().getString()
                                                            + " invited you to voice group '" + groupName + "'!"));
                                            ctx.getSource().sendSuccess(
                                                    () -> Component.literal("[Atom] Invited " + target.getName().getString() + " to '" + groupName + "'."),
                                                    false
                                            );
                                            return 1;
                                        }))));
                dispatcher.register(Commands.literal("atom")
                        .requires(src -> {
                            ServerPlayer player = src.getPlayer();
                            if (player == null) {
                                return true;
                            }
                            if (src.getServer() != null && src.getServer().getPlayerList().isOp(player.nameAndId())) {
                                return true;
                            }
                            return sessions.hasPermission(player.getUUID(), AtomPermissionProvider.PERM_ADMIN, false);
                        })
                        .then(Commands.literal("reload")
                                .executes(ctx -> {
                                    boolean ok = sessions.reloadConfig();
                                    ctx.getSource().sendSuccess(
                                            () -> Component.literal(ok
                                                    ? "[Atom] Reloaded atom-server.properties and applied SFU limits."
                                                    : "[Atom] Config reload unavailable."),
                                            true
                                    );
                                    return ok ? 1 : 0;
                                }))
                        .then(Commands.literal("status")
                                .executes(ctx -> {
                                    String msg = sessions.statusSummary();
                                    ctx.getSource().sendSuccess(() -> Component.literal(msg), false);
                                    return 1;
                                }))
                        .then(Commands.literal("mute")
                                .then(Commands.argument("player", EntityArgument.player())
                                        .executes(ctx -> {
                                            ServerPlayer target = EntityArgument.getPlayer(ctx, "player");
                                            sessions.mutePlayer(target.getUUID());
                                            ctx.getSource().sendSuccess(
                                                    () -> Component.literal("[Atom] Muted " + target.getName().getString()),
                                                    true
                                            );
                                            return 1;
                                        })))
                        .then(Commands.literal("unmute")
                                .then(Commands.argument("player", EntityArgument.player())
                                        .executes(ctx -> {
                                            ServerPlayer target = EntityArgument.getPlayer(ctx, "player");
                                            sessions.unmutePlayer(target.getUUID());
                                            ctx.getSource().sendSuccess(
                                                    () -> Component.literal("[Atom] Unmuted " + target.getName().getString()),
                                                    true
                                            );
                                            return 1;
                                        })))
                        .then(Commands.literal("zone")
                                .then(Commands.literal("add")
                                        .then(Commands.argument("name", StringArgumentType.word())
                                                .then(Commands.argument("radius", DoubleArgumentType.doubleArg(4.0, 512.0))
                                                        .executes(ctx -> {
                                                            String name = StringArgumentType.getString(ctx, "name");
                                                            double radius = DoubleArgumentType.getDouble(ctx, "radius");
                                                            var pos = ctx.getSource().getPosition();
                                                            sessions.addZone(name, pos.x, pos.y, pos.z, radius);
                                                            ctx.getSource().sendSuccess(
                                                                    () -> Component.literal("[Atom] Added broadcast zone '" + name + "' (r=" + Math.round(radius) + ")"),
                                                                    true
                                                            );
                                                            return 1;
                                                        }))))
                                .then(Commands.literal("remove")
                                        .then(Commands.argument("name", StringArgumentType.word())
                                                .executes(ctx -> {
                                                    String name = StringArgumentType.getString(ctx, "name");
                                                    boolean removed = sessions.removeZone(name);
                                                    ctx.getSource().sendSuccess(
                                                            () -> Component.literal(removed
                                                                    ? "[Atom] Removed zone '" + name + "'"
                                                                    : "[Atom] Zone not found: '" + name + "'"),
                                                            true
                                                    );
                                                    return removed ? 1 : 0;
                                                })))
                                .then(Commands.literal("list")
                                        .executes(ctx -> {
                                            var zones = sessions.listZones();
                                            String msg = zones.isEmpty()
                                                    ? "[Atom] No active broadcast zones."
                                                    : "[Atom] Zones: " + zones.stream()
                                                            .map(z -> z.name() + "(r=" + Math.round(z.radiusBlocks()) + ")")
                                                            .reduce((a, b) -> a + ", " + b).orElse("");
                                            ctx.getSource().sendSuccess(() -> Component.literal(msg), false);
                                            return zones.size();
                                        }))));
        });

        ServerPlayNetworking.registerGlobalReceiver(ClientHelloPayload.TYPE, (payload, context) -> {
            ServerPlayer player = context.player();
            MinecraftServer server = context.server();
            server.execute(() -> handleClientHello(server, player, payload));
        });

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
    }

    private void broadcastGroups(MinecraftServer server) {
        for (ServerPlayer p : server.getPlayerList().getPlayers()) {
            if (ServerPlayNetworking.canSend(p, GroupSyncPayload.TYPE)) {
                ServerPlayNetworking.send(p, GroupSyncPayload.fromCore(sessions.groupSyncFor(p.getUUID())));
            }
        }
    }
}
