package dev.atom.voice.server.paper;

import dev.atom.voice.api.AtomApi;
import dev.atom.voice.api.AtomPermissionProvider;
import dev.atom.voice.server.AtomServerCommands;
import dev.atom.voice.server.AtomServerSessionManager;
import dev.atom.voice.server.AtomWireCodec;
import org.bukkit.Bukkit;
import org.bukkit.command.Command;
import org.bukkit.command.CommandSender;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.Listener;
import org.bukkit.event.player.PlayerJoinEvent;
import org.bukkit.event.player.PlayerQuitEvent;
import org.bukkit.plugin.java.JavaPlugin;
import org.bukkit.plugin.messaging.PluginMessageListener;
import org.bukkit.scheduler.BukkitTask;

import java.io.IOException;
import java.util.UUID;

/**
 * Paper / Purpur server plugin adapter inside the unified `mod/server` universal JAR.
 */
public final class AtomPaperServerPlugin extends JavaPlugin implements PluginMessageListener, Listener {
    private final AtomServerSessionManager sessions = new AtomServerSessionManager();
    private BukkitTask maintenanceTask;
    private int maintenanceCounter = 0;

    @Override
    public void onEnable() {
        sessions.start(getDataFolder().toPath().toAbsolutePath().normalize());
        AtomApi.get().setPermissionProvider((uuid, node, def) -> {
            Player p = Bukkit.getPlayer(uuid);
            return p != null ? p.hasPermission(node) : def;
        });
        var messenger = getServer().getMessenger();
        messenger.registerIncomingPluginChannel(this, AtomWireCodec.CH_CLIENT_HELLO, this);
        messenger.registerIncomingPluginChannel(this, AtomWireCodec.CH_GROUP_ACTION, this);
        messenger.registerOutgoingPluginChannel(this, AtomWireCodec.CH_SESSION_INIT);
        messenger.registerOutgoingPluginChannel(this, AtomWireCodec.CH_PEER_KEY);
        messenger.registerOutgoingPluginChannel(this, AtomWireCodec.CH_GROUP_SYNC);
        getServer().getPluginManager().registerEvents(this, this);
        this.maintenanceTask = Bukkit.getScheduler().runTaskTimer(this, () -> {
            if (!sessions.listZones().isEmpty()) {
                for (Player p : Bukkit.getOnlinePlayers()) {
                    var loc = p.getLocation();
                    sessions.updatePlayerPosition(p.getUniqueId(), loc.getX(), loc.getY(), loc.getZ());
                }
            }
            if (sessions.config().sculkActivation) {
                for (UUID id : sessions.pollSpeakingPlayers(600)) {
                    Player p = Bukkit.getPlayer(id);
                    if (p != null && !p.isSneaking()) {
                        try {
                            p.getWorld().sendGameEvent(p, org.bukkit.GameEvent.RESONATE_10, p.getLocation().toVector());
                        } catch (Throwable ignored) {}
                    }
                }
            }
            if (++maintenanceCounter < 4) return;
            maintenanceCounter = 0;
            sessions.tickKeyRotation();
            if (!sessions.config().requireVoiceMod) return;
            for (UUID id : sessions.drainUnverifiedPlayers(10_000L)) {
                Player p = Bukkit.getPlayer(id);
                if (p != null) {
                    p.kickPlayer(sessions.config().kickMessage);
                }
            }
        }, 10L, 10L);
        getLogger().info("Atom Server (Paper) enabled (SFU UDP port=" + sessions.sfuPort() + ")");
    }

    @Override
    public void onDisable() {
        if (maintenanceTask != null) {
            maintenanceTask.cancel();
            maintenanceTask = null;
        }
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
                boolean ok = sessions.onGroupAction(player.getUniqueId(), action.op(), action.groupId(), action.name(), action.password(), action.groupType());
                if (!ok) {
                    player.sendPluginMessage(this, AtomWireCodec.CH_GROUP_SYNC, AtomWireCodec.encodeGroupSync(sessions.groupSyncFor(player.getUniqueId(), true)));
                } else {
                    broadcastGroups();
                }
            }
        } catch (IOException e) {
            getLogger().warning("Malformed Atom packet on " + channel + ": " + e.getMessage());
        }
    }

    @EventHandler
    public void onPlayerJoin(PlayerJoinEvent event) {
        sessions.onPlayerJoin(event.getPlayer().getUniqueId());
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

    @Override
    public boolean onCommand(CommandSender sender, Command command, String label, String[] args) {
        if (!"atom".equalsIgnoreCase(command.getName())) return false;
        AtomServerCommands.execute(sessions, new AtomServerCommands.PlatformAdapter() {
            @Override public UUID senderUuid() { return sender instanceof Player p ? p.getUniqueId() : null; }
            @Override public String senderName() { return sender.getName(); }
            @Override public boolean isAdmin() {
                return sender.isOp() || sender.hasPermission(AtomPermissionProvider.PERM_ADMIN);
            }
            @Override public double[] senderPosition() {
                if (sender instanceof Player p) {
                    var loc = p.getLocation();
                    return new double[]{loc.getX(), loc.getY(), loc.getZ()};
                }
                return new double[]{0, 0, 0};
            }
            @Override public UUID findOnlinePlayerUuid(String name) {
                Player p = Bukkit.getPlayerExact(name);
                return p != null ? p.getUniqueId() : null;
            }
            @Override public String findOnlinePlayerName(UUID uuid) {
                Player p = Bukkit.getPlayer(uuid);
                return p != null ? p.getName() : null;
            }
            @Override public void sendFeedback(String message, boolean broadcastToOps) { sender.sendMessage(message); }
            @Override public void sendError(String message) { sender.sendMessage(message); }
            @Override public void sendToPlayer(UUID playerUuid, String message) {
                Player p = Bukkit.getPlayer(playerUuid);
                if (p != null) p.sendMessage(message);
            }
        }, args);
        return true;
    }

    public AtomServerSessionManager sessions() {
        return sessions;
    }

    /**
     * Zero-dependency placeholder resolver for PlaceholderAPI / scoreboard integrations.
     * Supports: {@code connected}, {@code muted}, {@code broadcasting}, {@code group},
     * {@code peers}, and {@code status}.
     */
    public String resolvePlaceholder(Player player, String identifier) {
        if (identifier == null) return "";
        return switch (identifier.toLowerCase(java.util.Locale.ROOT)) {
            case "connected" -> (player != null && sessions.isConnected(player.getUniqueId())) ? "true" : "false";
            case "muted" -> (player != null && sessions.isMuted(player.getUniqueId())) ? "true" : "false";
            case "broadcasting" -> (player != null && sessions.isBroadcasting(player.getUniqueId())) ? "true" : "false";
            case "group" -> {
                if (player == null) yield "";
                String g = sessions.activeGroupNameFor(player.getUniqueId());
                yield g != null ? g : "";
            }
            case "peers" -> String.valueOf(Bukkit.getOnlinePlayers().size());
            case "status" -> sessions.statusSummary();
            default -> "";
        };
    }

    private void broadcastGroups() {
        for (Player p : Bukkit.getOnlinePlayers()) {
            p.sendPluginMessage(this, AtomWireCodec.CH_GROUP_SYNC, AtomWireCodec.encodeGroupSync(sessions.groupSyncFor(p.getUniqueId())));
        }
    }
}
