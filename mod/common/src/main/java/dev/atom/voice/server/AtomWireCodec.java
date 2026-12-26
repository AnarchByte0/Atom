package dev.atom.voice.server;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;

/**
 * Zero-dependency Minecraft `FriendlyByteBuf`-compatible binary codec for all Atom control payloads.
 * Enables byte-exact interoperability between Fabric, NeoForge, Paper/Purpur, and Velocity.
 */
public final class AtomWireCodec {
    public static final String CH_CLIENT_HELLO = "atom:client_hello";
    public static final String CH_SESSION_INIT = "atom:session_init";
    public static final String CH_PEER_KEY = "atom:peer_key";
    public static final String CH_GROUP_ACTION = "atom:group_action";
    public static final String CH_GROUP_SYNC = "atom:group_sync";

    public static final byte GROUP_OP_CREATE = 0;
    public static final byte GROUP_OP_JOIN = 1;
    public static final byte GROUP_OP_LEAVE = 2;

    private AtomWireCodec() {}

    public record ClientHello(int protocolVersion, int codecCaps) {}

    public record SessionInit(
            String udpHost,
            int udpPort,
            int senderId,
            byte[] mediaKey,
            byte[] controlKey,
            byte keyEpoch
    ) {}

    public record PeerKey(
            int peerId,
            UUID playerUuid,
            String playerName,
            byte[] mediaKey,
            byte keyEpoch,
            boolean removed
    ) {}

    public record GroupAction(byte op, String groupId, String name, String password) {}

    public record GroupEntry(String id, String name, boolean passwordProtected, int memberCount) {}

    public record GroupSync(List<GroupEntry> groups, String activeGroupId) {}

    public static byte[] encodeClientHello(ClientHello p) {
        ByteArrayOutputStream baos = new ByteArrayOutputStream(16);
        try (DataOutputStream out = new DataOutputStream(baos)) {
            writeVarInt(out, p.protocolVersion());
            out.writeInt(p.codecCaps());
        } catch (IOException ignored) {}
        return baos.toByteArray();
    }

    public static ClientHello decodeClientHello(byte[] data) throws IOException {
        try (DataInputStream in = new DataInputStream(new ByteArrayInputStream(data))) {
            return new ClientHello(readVarInt(in), in.readInt());
        }
    }

    public static byte[] encodeSessionInit(SessionInit p) {
        ByteArrayOutputStream baos = new ByteArrayOutputStream(96);
        try (DataOutputStream out = new DataOutputStream(baos)) {
            writeUtf(out, p.udpHost() == null ? "" : p.udpHost());
            out.writeInt(p.udpPort());
            out.writeShort(p.senderId());
            writeByteArray(out, p.mediaKey());
            writeByteArray(out, p.controlKey());
            out.writeByte(p.keyEpoch());
        } catch (IOException ignored) {}
        return baos.toByteArray();
    }

    public static SessionInit decodeSessionInit(byte[] data) throws IOException {
        try (DataInputStream in = new DataInputStream(new ByteArrayInputStream(data))) {
            return new SessionInit(
                    readUtf(in),
                    in.readInt(),
                    Short.toUnsignedInt(in.readShort()),
                    readByteArray(in, 32),
                    readByteArray(in, 32),
                    in.readByte()
            );
        }
    }

    public static byte[] encodePeerKey(PeerKey p) {
        ByteArrayOutputStream baos = new ByteArrayOutputStream(80);
        try (DataOutputStream out = new DataOutputStream(baos)) {
            out.writeShort(p.peerId());
            out.writeLong(p.playerUuid().getMostSignificantBits());
            out.writeLong(p.playerUuid().getLeastSignificantBits());
            writeUtf(out, p.playerName() == null ? "" : p.playerName());
            out.writeBoolean(p.removed());
            if (!p.removed()) {
                writeByteArray(out, p.mediaKey());
                out.writeByte(p.keyEpoch());
            }
        } catch (IOException ignored) {}
        return baos.toByteArray();
    }

    public static PeerKey decodePeerKey(byte[] data) throws IOException {
        try (DataInputStream in = new DataInputStream(new ByteArrayInputStream(data))) {
            int peerId = Short.toUnsignedInt(in.readShort());
            UUID uuid = new UUID(in.readLong(), in.readLong());
            String name = readUtf(in);
            boolean removed = in.readBoolean();
            byte[] key = removed ? new byte[0] : readByteArray(in, 32);
            byte epoch = removed ? 0 : in.readByte();
            return new PeerKey(peerId, uuid, name, key, epoch, removed);
        }
    }

    public static byte[] encodeGroupAction(GroupAction p) {
        ByteArrayOutputStream baos = new ByteArrayOutputStream(64);
        try (DataOutputStream out = new DataOutputStream(baos)) {
            out.writeByte(p.op());
            writeUtf(out, p.groupId() == null ? "" : p.groupId());
            writeUtf(out, p.name() == null ? "" : p.name());
            writeUtf(out, p.password() == null ? "" : p.password());
        } catch (IOException ignored) {}
        return baos.toByteArray();
    }

    public static GroupAction decodeGroupAction(byte[] data) throws IOException {
        try (DataInputStream in = new DataInputStream(new ByteArrayInputStream(data))) {
            return new GroupAction(in.readByte(), readUtf(in), readUtf(in), readUtf(in));
        }
    }

    public static byte[] encodeGroupSync(GroupSync p) {
        ByteArrayOutputStream baos = new ByteArrayOutputStream(128);
        try (DataOutputStream out = new DataOutputStream(baos)) {
            writeVarInt(out, p.groups().size());
            for (GroupEntry g : p.groups()) {
                writeUtf(out, g.id());
                writeUtf(out, g.name());
                out.writeBoolean(g.passwordProtected());
                writeVarInt(out, g.memberCount());
            }
            writeUtf(out, p.activeGroupId() == null ? "" : p.activeGroupId());
        } catch (IOException ignored) {}
        return baos.toByteArray();
    }

    public static GroupSync decodeGroupSync(byte[] data) throws IOException {
        try (DataInputStream in = new DataInputStream(new ByteArrayInputStream(data))) {
            int n = readVarInt(in);
            List<GroupEntry> list = new ArrayList<>(Math.min(n, 256));
            for (int i = 0; i < n; i++) {
                list.add(new GroupEntry(readUtf(in), readUtf(in), in.readBoolean(), readVarInt(in)));
            }
            return new GroupSync(list, readUtf(in));
        }
    }

    private static void writeVarInt(DataOutputStream out, int value) throws IOException {
        while ((value & ~0x7F) != 0) {
            out.writeByte((value & 0x7F) | 0x80);
            value >>>= 7;
        }
        out.writeByte(value);
    }

    private static int readVarInt(DataInputStream in) throws IOException {
        int numRead = 0;
        int result = 0;
        byte read;
        do {
            read = in.readByte();
            int value = (read & 0x7F);
            result |= (value << (7 * numRead));
            numRead++;
            if (numRead > 5) {
                throw new IOException("VarInt too big");
            }
        } while ((read & 0x80) != 0);
        return result;
    }

    private static void writeUtf(DataOutputStream out, String s) throws IOException {
        byte[] bytes = s.getBytes(StandardCharsets.UTF_8);
        writeVarInt(out, bytes.length);
        out.write(bytes);
    }

    private static String readUtf(DataInputStream in) throws IOException {
        int len = readVarInt(in);
        if (len < 0 || len > 32767) {
            throw new IOException("String length out of bounds: " + len);
        }
        byte[] bytes = in.readNBytes(len);
        if (bytes.length < len) {
            throw new IOException("Unexpected EOF reading string");
        }
        return new String(bytes, StandardCharsets.UTF_8);
    }

    private static void writeByteArray(DataOutputStream out, byte[] bytes) throws IOException {
        writeVarInt(out, bytes.length);
        out.write(bytes);
    }

    private static byte[] readByteArray(DataInputStream in, int maxLen) throws IOException {
        int len = readVarInt(in);
        if (len < 0 || len > maxLen) {
            throw new IOException("Byte array length out of bounds: " + len);
        }
        byte[] bytes = in.readNBytes(len);
        if (bytes.length < len) {
            throw new IOException("Unexpected EOF reading byte array");
        }
        return bytes;
    }
}
