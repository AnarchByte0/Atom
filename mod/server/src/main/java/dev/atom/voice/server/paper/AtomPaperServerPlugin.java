package dev.atom.voice.server.paper;

import dev.atom.voice.server.AtomServerSessionManager;
import dev.atom.voice.server.AtomWireCodec;
import org.bukkit.Bukkit;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.Listener;
import org.bukkit.event.player.PlayerQuitEvent;
import org.bukkit.plugin.java.JavaPlugin;
import org.bukkit.plugin.messaging.PluginMessageListener;

import java.io.IOException;
import java.util.UUID;

/**
 * Paper / Purpur server plugin adapter inside the unified `mod/server` universal JAR.
 */
public final class AtomPaperServerPlugin extends JavaPlugin implements PluginMessageListener, Listener {
    private final AtomServerSessionManager sessions = new AtomServerSessionManager();

    @Override
    public void onEnable() {
        sessions.start(getDataFolder().toPath().toAbsolutePath().normalize());
        var messenger = getServer().getMessenger();
        messenger.registerIncomingPluginChannel(this, AtomWireCodec.CH_CLIENT_HELLO, this);
        messenger.registerIncomingPluginChannel(this, AtomWireCodec.CH_GROUP_ACTION, this);
        messenger.registerOutgoingPluginChannel(this, AtomWireCodec.CH_SESSION_INIT);
        messenger.registerOutgoingPluginChannel(this, AtomWireCodec.CH_PEER_KEY);
        messenger.registerOutgoingPluginChannel(this, AtomWireCodec.CH_GROUP_SYNC);
        getServer().getPluginManager().registerEvents(this, this);
        getLogger().info("Atom Server (Paper) enabled (SFU UDP port=" + sessions.sfuPort() + ")");
    }

    @Override
    public void onDisable() {
        getServer().getMessenger().unregisterIncomingPluginChannel(this);
        getServer().getMessenger().unregisterOutgoingPluginChannel(this);
        sessions.stop();
    }

    @Override
    public void onPluginMessageReceived(String channel, Player player, byte[] message) {
        try {
            if (AtomWireCodec.CH_CLIENT_HELLO.equals(channel)) {
                AtomWireCodec.ClientHello hello = AtomWireCodec.decodeClientHello(message);
                handleHello(player, hello);
            } else if (AtomWireCodec.CH_GROUP_ACTION.equals(channel)) {
                AtomWireCodec.GroupAction action = AtomWireCodec.decodeGroupAction(message);
                sessions.onGroupAction(player.getUniqueId(), action.op(), action.groupId(), action.name(), action.password());
                broadcastGroups();
            }
        } catch (IOException e) {
            getLogger().warning("Malformed Atom packet on " + channel + ": " + e.getMessage());
        }
    }

    @EventHandler
    public void onPlayerQuit(PlayerQuitEvent event) {
        Player p = event.getPlayer();
        AtomWireCodec.PeerKey bye = sessions.onPlayerDisconnect(p.getUniqueId(), p.getName());
        if (bye != null) {
            byte[] encoded = AtomWireCodec.encodePeerKey(bye);
            for (Player other : Bukkit.getOnlinePlayers()) {
                if (!other.getUniqueId().equals(p.getUniqueId())) {
                    other.sendPluginMessage(this, AtomWireCodec.CH_PEER_KEY, encoded);
                }
            }
        }
        broadcastGroups();
    }

    private void handleHello(Player player, AtomWireCodec.ClientHello hello) {
        if (!sessions.isRunning()) return;
        UUID uuid = player.getUniqueId();
        var res = sessions.onClientHello(uuid, player.getName(), hello.protocolVersion(), hello.codecCaps());
        if (res == null) return;
        player.sendPluginMessage(this, AtomWireCodec.CH_SESSION_INIT, AtomWireCodec.encodeSessionInit(res.sessionInit()));
        for (AtomWireCodec.PeerKey other : res.existingPeersForJoiner()) {
            player.sendPluginMessage(this, AtomWireCodec.CH_PEER_KEY, AtomWireCodec.encodePeerKey(other));
        }
        byte[] announce = AtomWireCodec.encodePeerKey(res.announceNewToOthers());
        for (Player other : Bukkit.getOnlinePlayers()) {
            if (!other.getUniqueId().equals(uuid)) {
                other.sendPluginMessage(this, AtomWireCodec.CH_PEER_KEY, announce);
            }
        }
        player.sendPluginMessage(this, AtomWireCodec.CH_GROUP_SYNC, AtomWireCodec.encodeGroupSync(res.groupsForJoiner()));
    }

    private void broadcastGroups() {
        for (Player p : Bukkit.getOnlinePlayers()) {
            p.sendPluginMessage(this, AtomWireCodec.CH_GROUP_SYNC, AtomWireCodec.encodeGroupSync(sessions.groupSyncFor(p.getUniqueId())));
        }
    }
}
