package dev.atom.voice.server.fabric;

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
import net.fabricmc.fabric.api.networking.v1.ServerPlayConnectionEvents;
import net.fabricmc.fabric.api.networking.v1.ServerPlayNetworking;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.commands.Commands;
import net.minecraft.network.chat.Component;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerPlayer;

import java.util.UUID;

/**
 * Fabric Server adapter inside the unified `mod/server` universal JAR.
 */
public final class AtomFabricServerMod implements ModInitializer {
    private final AtomServerSessionManager sessions = new AtomServerSessionManager();

    @Override
    public void onInitialize() {
        AtomFabricServerPayloads.register();

        ServerLifecycleEvents.SERVER_STARTED.register(server ->
                sessions.start(FabricLoader.getInstance().getGameDir()));
        ServerLifecycleEvents.SERVER_STOPPED.register(server ->
                sessions.stop());

        CommandRegistrationCallback.EVENT.register((dispatcher, registryAccess, environment) ->
                dispatcher.register(Commands.literal("atom")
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
                                }))));

        ServerPlayNetworking.registerGlobalReceiver(ClientHelloPayload.TYPE, (payload, context) -> {
            ServerPlayer player = context.player();
            MinecraftServer server = context.server();
            server.execute(() -> handleClientHello(server, player, payload));
        });

        ServerPlayNetworking.registerGlobalReceiver(GroupActionPayload.TYPE, (payload, context) -> {
            ServerPlayer player = context.player();
            MinecraftServer server = context.server();
            server.execute(() -> {
                sessions.onGroupAction(player.getUUID(), payload.op(), payload.groupId(), payload.name(), payload.password());
                broadcastGroups(server);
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
                    init.mediaKey(), init.controlKey(), init.keyEpoch()));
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
