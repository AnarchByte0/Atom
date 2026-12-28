package dev.atom.voice.server;

import dev.atom.voice.api.AtomPermissionProvider;

import java.util.List;
import java.util.Locale;
import java.util.UUID;

/**
 * Shared command dispatch and formatting for all 4 server adapters
 * (Fabric, NeoForge, Paper/Purpur, and Velocity).
 */
public final class AtomServerCommands {
    public static final String USAGE = "[Atom] Usage: /atom <status|reload|broadcast|invite <player>|mute <player>|unmute <player>|zone <add|remove|list>|screen <add|remove|list>>";

    private AtomServerCommands() {}

    public interface PlatformAdapter {
        /** Sender UUID, or {@code null} when invoked from console. */
        UUID senderUuid();

        String senderName();

        boolean isAdmin();

        /** Sender world position `{x, y, z}`, or `{0, 0, 0}` if unavailable. */
        double[] senderPosition();

        UUID findOnlinePlayerUuid(String name);

        String findOnlinePlayerName(UUID uuid);

        void sendFeedback(String message, boolean broadcastToOps);

        void sendError(String message);

        void sendToPlayer(UUID playerUuid, String message);
    }

    public static boolean execute(AtomServerSessionManager sessions, PlatformAdapter ctx, String[] args) {
        if (args == null || args.length == 0) {
            if (!ctx.isAdmin()) {
                ctx.sendError("[Atom] No permission.");
                return false;
            }
            return executeStatus(sessions, ctx);
        }

        String sub = args[0].toLowerCase(Locale.ROOT);
        if ("invite".equals(sub)) {
            if (args.length < 2) {
                ctx.sendError("[Atom] Usage: /atom invite <player>");
                return false;
            }
            UUID target = ctx.findOnlinePlayerUuid(args[1]);
            if (target == null) {
                ctx.sendError("[Atom] Player not found: " + args[1]);
                return false;
            }
            String targetName = ctx.findOnlinePlayerName(target);
            return executeInvite(sessions, ctx, target, targetName != null ? targetName : args[1]);
        }

        if ("broadcast".equals(sub)) {
            return executeBroadcast(sessions, ctx);
        }

        if (!ctx.isAdmin()) {
            ctx.sendError("[Atom] No permission.");
            return false;
        }

        return switch (sub) {
            case "status" -> executeStatus(sessions, ctx);
            case "reload" -> executeReload(sessions, ctx);
            case "mute", "unmute" -> {
                if (args.length < 2) {
                    ctx.sendError("[Atom] Usage: /atom " + sub + " <player>");
                    yield false;
                }
                UUID target = ctx.findOnlinePlayerUuid(args[1]);
                if (target == null) {
                    ctx.sendError("[Atom] Player not found: " + args[1]);
                    yield false;
                }
                String targetName = ctx.findOnlinePlayerName(target);
                yield "mute".equals(sub)
                        ? executeMute(sessions, ctx, target, targetName != null ? targetName : args[1])
                        : executeUnmute(sessions, ctx, target, targetName != null ? targetName : args[1]);
            }
            case "zone" -> {
                if (args.length < 2) {
                    ctx.sendError("[Atom] Usage: /atom zone <add <name> <radius>|remove <name>|list>");
                    yield false;
                }
                String action = args[1].toLowerCase(Locale.ROOT);
                yield switch (action) {
                    case "list" -> executeZoneList(sessions, ctx) >= 0;
                    case "remove" -> {
                        if (args.length < 3) {
                            ctx.sendError("[Atom] Usage: /atom zone remove <name>");
                            yield false;
                        }
                        yield executeZoneRemove(sessions, ctx, args[2]);
                    }
                    case "add" -> {
                        if (args.length < 4) {
                            ctx.sendError("[Atom] Usage: /atom zone add <name> <radius>");
                            yield false;
                        }
                        double radius;
                        try {
                            radius = Double.parseDouble(args[3]);
                        } catch (NumberFormatException e) {
                            ctx.sendError("[Atom] Invalid radius: " + args[3]);
                            yield false;
                        }
                        if (radius < 4.0 || radius > 512.0) {
                            ctx.sendError("[Atom] Radius must be between 4 and 512.");
                            yield false;
                        }
                        double[] pos = ctx.senderPosition();
                        yield executeZoneAdd(sessions, ctx, args[2], pos[0], pos[1], pos[2], radius);
                    }
                    default -> {
                        ctx.sendError("[Atom] Usage: /atom zone <add <name> <radius>|remove <name>|list>");
                        yield false;
                    }
                };
            }
            case "screen" -> {
                if (args.length < 2) {
                    ctx.sendError("[Atom] Usage: /atom screen <add <name> <width> <height>|remove <name>|list>");
                    yield false;
                }
                String action = args[1].toLowerCase(Locale.ROOT);
                yield switch (action) {
                    case "list" -> executeScreenList(sessions, ctx) >= 0;
                    case "remove" -> {
                        if (args.length < 3) {
                            ctx.sendError("[Atom] Usage: /atom screen remove <name>");
                            yield false;
                        }
                        yield executeScreenRemove(sessions, ctx, args[2]);
                    }
                    case "add" -> {
                        if (args.length < 5) {
                            ctx.sendError("[Atom] Usage: /atom screen add <name> <width> <height>");
                            yield false;
                        }
                        float w;
                        float h;
                        try {
                            w = Float.parseFloat(args[3]);
                            h = Float.parseFloat(args[4]);
                        } catch (NumberFormatException e) {
                            ctx.sendError("[Atom] Invalid screen dimensions.");
                            yield false;
                        }
                        double[] pos = ctx.senderPosition();
                        yield executeScreenAdd(sessions, ctx, args[2], pos[0], pos[1], pos[2], w, h, 0f);
                    }
                    default -> {
                        ctx.sendError("[Atom] Usage: /atom screen <add <name> <width> <height>|remove <name>|list>");
                        yield false;
                    }
                };
            }
            default -> {
                ctx.sendError(USAGE);
                yield false;
            }
        };
    }

    public static boolean executeInvite(AtomServerSessionManager sessions, PlatformAdapter ctx, UUID targetUuid, String targetName) {
        UUID senderUuid = ctx.senderUuid();
        if (senderUuid == null) {
            ctx.sendError("[Atom] Only players can send group invites.");
            return false;
        }
        String groupName = sessions.activeGroupNameFor(senderUuid);
        if (groupName == null) {
            ctx.sendError("[Atom] You are not in a voice group.");
            return false;
        }
        ctx.sendToPlayer(targetUuid,
                "[Atom] " + ctx.senderName() + " invited you to voice group '" + groupName + "'!");
        ctx.sendFeedback("[Atom] Invited " + targetName + " to '" + groupName + "'.", false);
        return true;
    }

    public static boolean executeBroadcast(AtomServerSessionManager sessions, PlatformAdapter ctx) {
        UUID senderUuid = ctx.senderUuid();
        if (senderUuid == null) {
            ctx.sendError("[Atom] Only players can toggle voice broadcast.");
            return false;
        }
        if (!sessions.config().allowBroadcast) {
            ctx.sendError("[Atom] Voice broadcast is disabled on this server.");
            return false;
        }
        if (!ctx.isAdmin() && !sessions.hasPermission(senderUuid, AtomPermissionProvider.PERM_BROADCAST, false)) {
            ctx.sendError("[Atom] No permission (requires " + AtomPermissionProvider.PERM_BROADCAST + ").");
            return false;
        }
        boolean enabled = sessions.toggleBroadcast(senderUuid);
        ctx.sendFeedback(enabled
                ? "[Atom] Server-wide voice broadcast ENABLED."
                : "[Atom] Server-wide voice broadcast DISABLED.", true);
        return true;
    }

    public static boolean executeStatus(AtomServerSessionManager sessions, PlatformAdapter ctx) {
        ctx.sendFeedback(sessions.statusSummary(), false);
        return true;
    }

    public static boolean executeReload(AtomServerSessionManager sessions, PlatformAdapter ctx) {
        boolean ok = sessions.reloadConfig();
        ctx.sendFeedback(ok
                ? "[Atom] Reloaded atom-server.properties and applied SFU limits."
                : "[Atom] Config reload unavailable.", true);
        return ok;
    }

    public static boolean executeMute(AtomServerSessionManager sessions, PlatformAdapter ctx, UUID targetUuid, String targetName) {
        sessions.mutePlayer(targetUuid);
        ctx.sendFeedback("[Atom] Muted " + targetName, true);
        return true;
    }

    public static boolean executeUnmute(AtomServerSessionManager sessions, PlatformAdapter ctx, UUID targetUuid, String targetName) {
        sessions.unmutePlayer(targetUuid);
        ctx.sendFeedback("[Atom] Unmuted " + targetName, true);
        return true;
    }

    public static boolean executeZoneAdd(
            AtomServerSessionManager sessions,
            PlatformAdapter ctx,
            String name,
            double x,
            double y,
            double z,
            double radius
    ) {
        sessions.addZone(name, x, y, z, radius);
        ctx.sendFeedback("[Atom] Added broadcast zone '" + name + "' (r=" + Math.round(radius) + ")", true);
        return true;
    }

    public static boolean executeZoneRemove(AtomServerSessionManager sessions, PlatformAdapter ctx, String name) {
        boolean removed = sessions.removeZone(name);
        ctx.sendFeedback(removed
                ? "[Atom] Removed zone '" + name + "'"
                : "[Atom] Zone not found: '" + name + "'", true);
        return removed;
    }

    public static int executeZoneList(AtomServerSessionManager sessions, PlatformAdapter ctx) {
        List<AtomServerSessionManager.BroadcastZone> zones = sessions.listZones();
        String msg = zones.isEmpty()
                ? "[Atom] No active broadcast zones."
                : "[Atom] Zones: " + zones.stream()
                        .map(z -> z.name() + "(r=" + Math.round(z.radiusBlocks()) + ")")
                        .reduce((a, b) -> a + ", " + b).orElse("");
        ctx.sendFeedback(msg, false);
        return zones.size();
    }

    public static boolean executeScreenAdd(
            AtomServerSessionManager sessions,
            PlatformAdapter ctx,
            String name,
            double x,
            double y,
            double z,
            float width,
            float height,
            float yaw
    ) {
        var ws = sessions.addWorldScreen(name, x, y, z, width, height, yaw);
        if (ws == null) {
            ctx.sendError("[Atom] Invalid screen name.");
            return false;
        }
        ctx.sendFeedback("[Atom] Added screen '" + ws.name() + "' (id=" + ws.screenId() + ", " + ws.width() + "x" + ws.height() + ")", true);
        return true;
    }

    public static boolean executeScreenRemove(AtomServerSessionManager sessions, PlatformAdapter ctx, String name) {
        boolean removed = sessions.removeWorldScreen(name);
        ctx.sendFeedback(removed
                ? "[Atom] Removed screen '" + name + "'"
                : "[Atom] Screen not found: '" + name + "'", true);
        return removed;
    }

    public static int executeScreenList(AtomServerSessionManager sessions, PlatformAdapter ctx) {
        List<AtomServerSessionManager.WorldScreen> screens = sessions.listWorldScreens();
        String msg = screens.isEmpty()
                ? "[Atom] No active world screens."
                : "[Atom] Screens: " + screens.stream()
                        .map(s -> s.name() + "(id=" + s.screenId() + "," + s.width() + "x" + s.height() + ")")
                        .reduce((a, b) -> a + ", " + b).orElse("");
        ctx.sendFeedback(msg, false);
        return screens.size();
    }
}
