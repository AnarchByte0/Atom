package dev.atom.voice.api;

import java.util.UUID;

/**
 * Permission hook for server integrations (e.g. LuckPerms, Fabric Permissions API, Bukkit).
 */
@FunctionalInterface
public interface AtomPermissionProvider {
    String PERM_VIDEO = "atom.video";
    String PERM_GROUPS = "atom.groups";
    String PERM_PRIORITY = "atom.priority";
    String PERM_BROADCAST = "atom.broadcast";
    String PERM_ADMIN = "atom.admin";

    /**
     * Checks whether a player holds the given permission node.
     *
     * @param playerId     player UUID
     * @param node         permission node (see {@code PERM_*} constants)
     * @param defaultValue fallback when no permission plugin decides
     * @return true if allowed
     */
    boolean hasPermission(UUID playerId, String node, boolean defaultValue);
}
