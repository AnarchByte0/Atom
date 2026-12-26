package dev.atom.voice.ui;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.UUID;

/**
 * Loader-agnostic voice group / room state (synced with server packets once multiplayer transport connects).
 */
public final class AtomGroupState {
    public record GroupInfo(String id, String name, boolean passwordProtected, int memberCount) {}

    private final List<GroupInfo> groups = new ArrayList<>();
    private final java.util.Map<String, String> localPasswords = new java.util.HashMap<>();
    private String activeGroupId = null;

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
        String name = rawName == null ? "" : rawName.trim();
        if (name.isEmpty()) {
            name = "Group " + (groups.size() + 1);
        }
        String pw = rawPassword == null ? "" : rawPassword.trim();
        String id = UUID.randomUUID().toString().substring(0, 8);
        leaveGroup();
        GroupInfo info = new GroupInfo(id, name, !pw.isEmpty(), 1);
        groups.add(info);
        if (!pw.isEmpty()) {
            localPasswords.put(id, pw);
        }
        activeGroupId = id;
        return info;
    }

    public boolean joinGroup(String id, String password) {
        for (int i = 0; i < groups.size(); i++) {
            GroupInfo g = groups.get(i);
            if (!g.id().equals(id)) continue;
            if (g.passwordProtected()) {
                String expected = localPasswords.getOrDefault(id, "");
                if (!expected.isEmpty() && !expected.equals(password == null ? "" : password.trim())) {
                    return false;
                }
            }
            leaveGroup();
            groups.set(i, new GroupInfo(g.id(), g.name(), g.passwordProtected(), g.memberCount() + 1));
            activeGroupId = id;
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
    }

    public void leaveGroup() {
        if (activeGroupId == null) return;
        for (int i = 0; i < groups.size(); i++) {
            GroupInfo g = groups.get(i);
            if (g.id().equals(activeGroupId)) {
                int remaining = Math.max(0, g.memberCount() - 1);
                if (remaining == 0) {
                    groups.remove(i);
                    localPasswords.remove(g.id());
                } else {
                    groups.set(i, new GroupInfo(g.id(), g.name(), g.passwordProtected(), remaining));
                }
                break;
            }
        }
        activeGroupId = null;
    }
}
