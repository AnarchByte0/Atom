package dev.atom.voice.ui;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.UUID;
import java.util.concurrent.atomic.AtomicLong;

/**
 * Loader-agnostic voice group / room state (synced with server packets once multiplayer transport connects).
 */
public final class AtomGroupState {
    public enum GroupType {
        NORMAL((short) 0, "Звичайна"),
        OPEN((short) 1, "Відкрита"),
        ISOLATED((short) 2, "Ізольована");

        private final short code;
        private final String label;

        GroupType(short code, String label) {
            this.code = code;
            this.label = label;
        }

        public short code() { return code; }
        public String label() { return label; }

        public GroupType next() {
            GroupType[] vals = values();
            return vals[(ordinal() + 1) % vals.length];
        }

        public static GroupType fromCode(short code) {
            return switch (code) {
                case 1 -> OPEN;
                case 2 -> ISOLATED;
                default -> NORMAL;
            };
        }
    }

    public record GroupInfo(
            String id,
            String name,
            boolean passwordProtected,
            int memberCount,
            GroupType type,
            boolean persistent
    ) {
        public GroupInfo(String id, String name, boolean passwordProtected, int memberCount) {
            this(id, name, passwordProtected, memberCount, GroupType.NORMAL, false);
        }
    }

    private final List<GroupInfo> groups = new ArrayList<>();
    private final java.util.Map<String, String> localPasswords = new java.util.HashMap<>();
    private String activeGroupId = null;
    private volatile boolean groupsEnabled = true;
    private volatile String lastError = "";
    private final AtomicLong revision = new AtomicLong(0);

    public long revision() { return revision.get(); }
    public boolean groupsEnabled() { return groupsEnabled; }
    public void setGroupsEnabled(boolean enabled) {
        if (this.groupsEnabled != enabled) {
            this.groupsEnabled = enabled;
            revision.incrementAndGet();
        }
    }
    public String lastError() { return lastError; }
    public void setLastError(String err) {
        String next = err == null ? "" : err;
        if (!this.lastError.equals(next)) {
            this.lastError = next;
            revision.incrementAndGet();
        }
    }

    public List<GroupInfo> listGroups() {
        return Collections.unmodifiableList(groups);
    }

    public GroupInfo activeGroup() {
        if (activeGroupId == null) return null;
        for (GroupInfo g : groups) {
            if (g.id().equals(activeGroupId)) return g;
        }
        return null;
    }

    public GroupInfo createGroup(String rawName, String rawPassword) {
        return createGroup(rawName, rawPassword, GroupType.NORMAL);
    }

    public GroupInfo createGroup(String rawName, String rawPassword, GroupType type) {
        String name = rawName == null ? "" : rawName.trim();
        if (name.isEmpty()) {
            name = "Group " + (groups.size() + 1);
        }
        String pw = rawPassword == null ? "" : rawPassword.trim();
        String id = UUID.randomUUID().toString().substring(0, 8);
        leaveGroup();
        GroupInfo info = new GroupInfo(id, name, !pw.isEmpty(), 1, type == null ? GroupType.NORMAL : type, false);
        groups.add(info);
        if (!pw.isEmpty()) {
            localPasswords.put(id, pw);
        }
        activeGroupId = id;
        lastError = "";
        revision.incrementAndGet();
        return info;
    }

    public boolean joinGroup(String id, String password) {
        for (int i = 0; i < groups.size(); i++) {
            GroupInfo g = groups.get(i);
            if (!g.id().equals(id)) continue;
            if (g.passwordProtected()) {
                String expected = localPasswords.getOrDefault(id, "");
                if (!expected.isEmpty() && !expected.equals(password == null ? "" : password.trim())) {
                    lastError = "Невірний пароль";
                    revision.incrementAndGet();
                    return false;
                }
            }
            leaveGroup();
            groups.set(i, new GroupInfo(g.id(), g.name(), g.passwordProtected(), g.memberCount() + 1, g.type(), g.persistent()));
            activeGroupId = id;
            lastError = "";
            revision.incrementAndGet();
            return true;
        }
        return false;
    }

    public void replaceFromServer(List<GroupInfo> synced, String activeId) {
        groups.clear();
        localPasswords.clear();
        if (synced != null) {
            groups.addAll(synced);
        }
        this.activeGroupId = (activeId == null || activeId.isEmpty()) ? null : activeId;
        revision.incrementAndGet();
    }

    public void leaveGroup() {
        if (activeGroupId == null) return;
        for (int i = 0; i < groups.size(); i++) {
            GroupInfo g = groups.get(i);
            if (g.id().equals(activeGroupId)) {
                int remaining = Math.max(0, g.memberCount() - 1);
                if (remaining == 0 && !g.persistent()) {
                    groups.remove(i);
                    localPasswords.remove(g.id());
                } else {
                    groups.set(i, new GroupInfo(g.id(), g.name(), g.passwordProtected(), remaining, g.type(), g.persistent()));
                }
                break;
            }
        }
        activeGroupId = null;
        lastError = "";
        revision.incrementAndGet();
    }
}
