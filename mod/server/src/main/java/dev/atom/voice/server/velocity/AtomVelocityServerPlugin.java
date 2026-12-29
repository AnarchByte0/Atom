package dev.atom.voice.server.velocity;

import com.google.inject.Inject;
import com.velocitypowered.api.command.CommandSource;
import com.velocitypowered.api.command.SimpleCommand;
import com.velocitypowered.api.event.Subscribe;
import com.velocitypowered.api.event.connection.DisconnectEvent;
import com.velocitypowered.api.event.connection.PluginMessageEvent;
import com.velocitypowered.api.event.connection.PostLoginEvent;
import com.velocitypowered.api.event.proxy.ProxyInitializeEvent;
import com.velocitypowered.api.event.proxy.ProxyShutdownEvent;
import com.velocitypowered.api.plugin.Plugin;
import com.velocitypowered.api.plugin.annotation.DataDirectory;
import com.velocitypowered.api.proxy.Player;
import com.velocitypowered.api.proxy.ProxyServer;
import com.velocitypowered.api.proxy.messages.ChannelIdentifier;
import com.velocitypowered.api.proxy.messages.MinecraftChannelIdentifier;
import com.velocitypowered.api.scheduler.ScheduledTask;
import dev.atom.voice.api.AtomPermissionProvider;
import dev.atom.voice.server.AtomServerCommands;
import dev.atom.voice.server.AtomServerSessionManager;
import dev.atom.voice.server.AtomWireCodec;
import net.kyori.adventure.text.Component;
import org.slf4j.Logger;

import java.io.IOException;
import java.nio.file.Path;
import java.util.UUID;
import java.util.concurrent.TimeUnit;

/**
 * Velocity proxy plugin adapter inside the unified `mod/server` universal JAR.
 */
@Plugin(
        id = "atom",
        name = "Atom Server",
        version = "3.0.18",
        description = "Unified Atom Voice and Video server mod/plugin (Fabric, NeoForge, Paper/Purpur, Velocity)",
        authors = {"AtomVoice"}
)
public final class AtomVelocityServerPlugin {
    private static final MinecraftChannelIdentifier CH_HELLO = MinecraftChannelIdentifier.from(AtomWireCodec.CH_CLIENT_HELLO);
    private static final MinecraftChannelIdentifier CH_INIT = MinecraftChannelIdentifier.from(AtomWireCodec.CH_SESSION_INIT);
    private static final MinecraftChannelIdentifier CH_PEER_KEY = MinecraftChannelIdentifier.from(AtomWireCodec.CH_PEER_KEY);
    private static final MinecraftChannelIdentifier CH_GROUP_ACTION = MinecraftChannelIdentifier.from(AtomWireCodec.CH_GROUP_ACTION);
    private static final MinecraftChannelIdentifier CH_GROUP_SYNC = MinecraftChannelIdentifier.from(AtomWireCodec.CH_GROUP_SYNC);

    private final ProxyServer proxy;
    private final Logger logger;
    private final Path dataDir;
    private final AtomServerSessionManager sessions = new AtomServerSessionManager();
    private ScheduledTask maintenanceTask;

    @Inject
    public AtomVelocityServerPlugin(ProxyServer proxy, Logger logger, @DataDirectory Path dataDir) {
        this.proxy = proxy;
        this.logger = logger;
        this.dataDir = dataDir;
    }

    @Subscribe
    public void onProxyInitialize(ProxyInitializeEvent event) {
        sessions.start(dataDir.toAbsolutePath().normalize());
        proxy.getChannelRegistrar().register(CH_HELLO, CH_INIT, CH_PEER_KEY, CH_GROUP_ACTION, CH_GROUP_SYNC);
        var cm = proxy.getCommandManager();
        cm.register(cm.metaBuilder("atom").plugin(this).build(), (SimpleCommand) invocation -> {
            CommandSource source = invocation.source();
            AtomServerCommands.execute(sessions, new AtomServerCommands.PlatformAdapter() {
                @Override public UUID senderUuid() { return source instanceof Player p ? p.getUniqueId() : null; }
                @Override public String senderName() { return source instanceof Player p ? p.getUsername() : "Console"; }
                @Override public boolean isAdmin() {
                    return !(source instanceof Player) || source.hasPermission(AtomPermissionProvider.PERM_ADMIN);
                }
                @Override public double[] senderPosition() { return new double[]{0, 0, 0}; }
                @Override public UUID findOnlinePlayerUuid(String name) {
                    return proxy.getPlayer(name).map(Player::getUniqueId).orElse(null);
                }
                @Override public String findOnlinePlayerName(UUID uuid) {
                    return proxy.getPlayer(uuid).map(Player::getUsername).orElse(null);
                }
                @Override public void sendFeedback(String message, boolean broadcastToOps) {
                    source.sendMessage(Component.text(message));
                }
                @Override public void sendError(String message) {
                    source.sendMessage(Component.text(message));
                }
                @Override public void sendToPlayer(UUID playerUuid, String message) {
                    proxy.getPlayer(playerUuid).ifPresent(p -> p.sendMessage(Component.text(message)));
                }
            }, invocation.arguments());
        });
        this.maintenanceTask = proxy.getScheduler().buildTask(this, () -> {
            sessions.tickKeyRotation();
            if (!sessions.config().requireVoiceMod) return;
            for (UUID id : sessions.drainUnverifiedPlayers(10_000L)) {
                proxy.getPlayer(id).ifPresent(p -> p.disconnect(Component.text(sessions.config().kickMessage)));
            }
        }).repeat(2, TimeUnit.SECONDS).schedule();
        logger.info("Atom Server (Velocity) initialized (SFU UDP port={})", sessions.sfuPort());
    }

    @Subscribe
    public void onProxyShutdown(ProxyShutdownEvent event) {
        if (maintenanceTask != null) {
            maintenanceTask.cancel();
            maintenanceTask = null;
        }
        sessions.stop();
    }

    @Subscribe
    public void onPostLogin(PostLoginEvent event) {
        sessions.onPlayerJoin(event.getPlayer().getUniqueId());
    }

    @Subscribe
    public void onPluginMessage(PluginMessageEvent event) {
        if (!(event.getSource() instanceof Player player)) return;
        ChannelIdentifier id = event.getIdentifier();
        if (!id.equals(CH_HELLO) && !id.equals(CH_GROUP_ACTION)) return;
        event.setResult(PluginMessageEvent.ForwardResult.handled());
        try {
            if (id.equals(CH_HELLO)) {
                AtomWireCodec.ClientHello hello = AtomWireCodec.decodeClientHello(event.getData());
                handleHello(player, hello);
            } else {
                AtomWireCodec.GroupAction action = AtomWireCodec.decodeGroupAction(event.getData());
                boolean ok = sessions.onGroupAction(player.getUniqueId(), action.op(), action.groupId(), action.name(), action.password(), action.groupType());
                if (!ok) {
                    player.sendPluginMessage(CH_GROUP_SYNC, AtomWireCodec.encodeGroupSync(sessions.groupSyncFor(player.getUniqueId(), true)));
                } else {
                    broadcastGroups();
                }
            }
        } catch (IOException e) {
            logger.warn("Malformed Atom packet on {}: {}", id.getId(), e.getMessage());
        }
    }

    @Subscribe
    public void onDisconnect(DisconnectEvent event) {
        Player p = event.getPlayer();
        AtomWireCodec.PeerKey bye = sessions.onPlayerDisconnect(p.getUniqueId(), p.getUsername());
        if (bye != null) {
            byte[] encoded = AtomWireCodec.encodePeerKey(bye);
            for (Player other : proxy.getAllPlayers()) {
                if (!other.getUniqueId().equals(p.getUniqueId())) {
                    other.sendPluginMessage(CH_PEER_KEY, encoded);
                }
            }
        }
        broadcastGroups();
    }

    private void handleHello(Player player, AtomWireCodec.ClientHello hello) {
        if (!sessions.isRunning()) return;
        UUID uuid = player.getUniqueId();
        var res = sessions.onClientHello(uuid, player.getUsername(), hello.protocolVersion(), hello.codecCaps());
        if (res == null) return;
        player.sendPluginMessage(CH_INIT, AtomWireCodec.encodeSessionInit(res.sessionInit()));
        for (AtomWireCodec.PeerKey other : res.existingPeersForJoiner()) {
            player.sendPluginMessage(CH_PEER_KEY, AtomWireCodec.encodePeerKey(other));
        }
        byte[] announce = AtomWireCodec.encodePeerKey(res.announceNewToOthers());
        for (Player other : proxy.getAllPlayers()) {
            if (!other.getUniqueId().equals(uuid)) {
                other.sendPluginMessage(CH_PEER_KEY, announce);
            }
        }
        player.sendPluginMessage(CH_GROUP_SYNC, AtomWireCodec.encodeGroupSync(res.groupsForJoiner()));
    }

    private void broadcastGroups() {
        for (Player p : proxy.getAllPlayers()) {
            p.sendPluginMessage(CH_GROUP_SYNC, AtomWireCodec.encodeGroupSync(sessions.groupSyncFor(p.getUniqueId())));
        }
    }
}
