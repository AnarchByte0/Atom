//! Rust server-side session, voice group, broadcast zone, and compact wire codec manager.
//! Replaces duplicated Java state management across Fabric, NeoForge, Paper, and Velocity.

use rustc_hash::FxHashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum GroupType {
    Normal = 0,
    Open = 1,
    Isolated = 2,
}

impl GroupType {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Open,
            2 => Self::Isolated,
            _ => Self::Normal,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PlayerSession {
    pub sender_id: u16,
    pub uuid: [u8; 16],
    pub name: String,
    pub group_id: u32,
    pub muted: bool,
    pub broadcasting: bool,
}

#[derive(Debug, Clone)]
pub struct VoiceGroup {
    pub id: u32,
    pub name: String,
    pub password: Option<String>,
    pub group_type: GroupType,
    pub members: Vec<u16>,
}

#[derive(Debug, Clone)]
pub struct BroadcastZone {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub radius: f32,
}

/// Authoritative server-side manager for player sessions, voice groups, and broadcast zones.
#[derive(Debug, Default)]
pub struct SessionManager {
    next_sender_id: u16,
    next_group_id: u32,
    sessions: FxHashMap<u16, PlayerSession>,
    uuid_to_sender: FxHashMap<[u8; 16], u16>,
    groups: FxHashMap<u32, VoiceGroup>,
    zones: FxHashMap<String, BroadcastZone>,
}

impl SessionManager {
    pub fn new() -> Self {
        Self {
            next_sender_id: 1,
            next_group_id: 1,
            sessions: FxHashMap::default(),
            uuid_to_sender: FxHashMap::default(),
            groups: FxHashMap::default(),
            zones: FxHashMap::default(),
        }
    }

    pub fn join_player(&mut self, uuid: [u8; 16], name: String) -> u16 {
        if let Some(&existing) = self.uuid_to_sender.get(&uuid) {
            return existing;
        }
        while self.next_sender_id == 0 || self.sessions.contains_key(&self.next_sender_id) {
            self.next_sender_id = self.next_sender_id.wrapping_add(1);
        }
        let sender_id = self.next_sender_id;
        self.next_sender_id = self.next_sender_id.wrapping_add(1);
        self.uuid_to_sender.insert(uuid, sender_id);
        self.sessions.insert(
            sender_id,
            PlayerSession {
                sender_id,
                uuid,
                name,
                group_id: 0,
                muted: false,
                broadcasting: false,
            },
        );
        sender_id
    }

    pub fn leave_player(&mut self, sender_id: u16) -> Option<PlayerSession> {
        self.leave_group(sender_id);
        let session = self.sessions.remove(&sender_id)?;
        self.uuid_to_sender.remove(&session.uuid);
        Some(session)
    }

    pub fn create_group(
        &mut self,
        owner: u16,
        name: String,
        password: Option<String>,
        group_type: GroupType,
    ) -> u32 {
        self.leave_group(owner);
        while self.next_group_id == 0 || self.groups.contains_key(&self.next_group_id) {
            self.next_group_id = self.next_group_id.wrapping_add(1);
        }
        let gid = self.next_group_id;
        self.next_group_id = self.next_group_id.wrapping_add(1);
        let mut members = Vec::new();
        if let Some(s) = self.sessions.get_mut(&owner) {
            s.group_id = gid;
            members.push(owner);
        }
        self.groups.insert(
            gid,
            VoiceGroup {
                id: gid,
                name,
                password: password.filter(|p| !p.is_empty()),
                group_type,
                members,
            },
        );
        gid
    }

    pub fn join_group(&mut self, sender_id: u16, group_id: u32, password: Option<&str>) -> bool {
        let Some(group) = self.groups.get(&group_id) else {
            return false;
        };
        if let Some(expected) = group.password.as_deref()
            && password != Some(expected)
        {
            return false;
        }
        if !self.sessions.contains_key(&sender_id) {
            return false;
        }
        self.leave_group(sender_id);
        if let Some(group) = self.groups.get_mut(&group_id)
            && !group.members.contains(&sender_id)
        {
            group.members.push(sender_id);
        }
        if let Some(s) = self.sessions.get_mut(&sender_id) {
            s.group_id = group_id;
        }
        true
    }

    pub fn leave_group(&mut self, sender_id: u16) {
        let Some(s) = self.sessions.get_mut(&sender_id) else {
            return;
        };
        let gid = s.group_id;
        s.group_id = 0;
        if gid == 0 {
            return;
        }
        let mut empty = false;
        if let Some(group) = self.groups.get_mut(&gid) {
            if let Some(pos) = group.members.iter().position(|&id| id == sender_id) {
                group.members.swap_remove(pos);
            }
            empty = group.members.is_empty();
        }
        if empty {
            self.groups.remove(&gid);
        }
    }

    pub fn toggle_broadcast(&mut self, sender_id: u16) -> bool {
        let Some(s) = self.sessions.get_mut(&sender_id) else {
            return false;
        };
        s.broadcasting = !s.broadcasting;
        s.broadcasting
    }

    pub fn set_muted(&mut self, sender_id: u16, muted: bool) -> bool {
        let Some(s) = self.sessions.get_mut(&sender_id) else {
            return false;
        };
        s.muted = muted;
        true
    }

    pub fn add_zone(&mut self, name: String, x: f64, y: f64, z: f64, radius: f32) {
        self.zones.insert(
            name.clone(),
            BroadcastZone {
                name,
                x,
                y,
                z,
                radius: radius.max(0.0),
            },
        );
    }

    pub fn remove_zone(&mut self, name: &str) -> bool {
        self.zones.remove(name).is_some()
    }

    pub fn peer_count(&self) -> usize {
        self.sessions.len()
    }

    pub fn group_count(&self) -> usize {
        self.groups.len()
    }

    pub fn zone_count(&self) -> usize {
        self.zones.len()
    }

    pub fn session(&self, sender_id: u16) -> Option<&PlayerSession> {
        self.sessions.get(&sender_id)
    }

    pub fn group(&self, group_id: u32) -> Option<&VoiceGroup> {
        self.groups.get(&group_id)
    }
}

/// Compact wire codec: `[sender_id: u16 LE][uuid: 16B][name_len: u16 LE][name_utf8]`.
pub fn encode_peer_join(sender_id: u16, uuid: &[u8; 16], name: &str) -> Vec<u8> {
    let name_bytes = name.as_bytes();
    let len = name_bytes.len().min(u16::MAX as usize);
    let mut out = Vec::with_capacity(2 + 16 + 2 + len);
    out.extend_from_slice(&sender_id.to_le_bytes());
    out.extend_from_slice(uuid);
    out.extend_from_slice(&(len as u16).to_le_bytes());
    out.extend_from_slice(&name_bytes[..len]);
    out
}

/// Decodes a packet produced by [`encode_peer_join`].
pub fn decode_peer_join(buf: &[u8]) -> Option<(u16, [u8; 16], String)> {
    if buf.len() < 20 {
        return None;
    }
    let sender_id = u16::from_le_bytes([buf[0], buf[1]]);
    let mut uuid = [0u8; 16];
    uuid.copy_from_slice(&buf[2..18]);
    let name_len = u16::from_le_bytes([buf[18], buf[19]]) as usize;
    if buf.len() < 20 + name_len {
        return None;
    }
    let name = std::str::from_utf8(&buf[20..20 + name_len]).ok()?.to_string();
    Some((sender_id, uuid, name))
}

/// Compact wire codec for group summaries: `[id: u32 LE][type: u8][has_pw: u8][count: u16 LE][name_len: u16 LE][name_utf8]`.
pub fn encode_group_summary(g: &VoiceGroup) -> Vec<u8> {
    let name_bytes = g.name.as_bytes();
    let nlen = name_bytes.len().min(u16::MAX as usize);
    let mut out = Vec::with_capacity(10 + nlen);
    out.extend_from_slice(&g.id.to_le_bytes());
    out.push(g.group_type as u8);
    out.push(u8::from(g.password.is_some()));
    out.extend_from_slice(&(g.members.len().min(u16::MAX as usize) as u16).to_le_bytes());
    out.extend_from_slice(&(nlen as u16).to_le_bytes());
    out.extend_from_slice(&name_bytes[..nlen]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_groups_zones_and_broadcast_lifecycle() {
        let mut mgr = SessionManager::new();
        let a = mgr.join_player([1u8; 16], "Alice".into());
        let b = mgr.join_player([2u8; 16], "Bob".into());
        assert_eq!(mgr.peer_count(), 2);

        let gid = mgr.create_group(a, "Squad".into(), Some("secret".into()), GroupType::Isolated);
        assert_eq!(mgr.group_count(), 1);
        assert!(!mgr.join_group(b, gid, Some("wrong")));
        assert!(mgr.join_group(b, gid, Some("secret")));
        assert_eq!(mgr.group(gid).unwrap().members.len(), 2);

        assert!(mgr.toggle_broadcast(a));
        assert!(!mgr.toggle_broadcast(a));

        mgr.add_zone("Spawn".into(), 0.0, 64.0, 0.0, 128.0);
        assert_eq!(mgr.zone_count(), 1);
        assert!(mgr.remove_zone("Spawn"));
        assert_eq!(mgr.zone_count(), 0);

        mgr.leave_player(a);
        assert_eq!(mgr.group_count(), 1);
        mgr.leave_player(b);
        assert_eq!(mgr.group_count(), 0);
        assert_eq!(mgr.peer_count(), 0);
    }

    #[test]
    fn peer_join_and_group_summary_wire_roundtrip() {
        let uuid = [0xABu8; 16];
        let enc = encode_peer_join(42, &uuid, "Steve");
        let (sid, out_uuid, name) = decode_peer_join(&enc).expect("decode");
        assert_eq!(sid, 42);
        assert_eq!(out_uuid, uuid);
        assert_eq!(name, "Steve");

        let g = VoiceGroup {
            id: 7,
            name: "Base".into(),
            password: Some("123".into()),
            group_type: GroupType::Open,
            members: vec![1, 2],
        };
        let gs = encode_group_summary(&g);
        assert_eq!(u32::from_le_bytes([gs[0], gs[1], gs[2], gs[3]]), 7);
        assert_eq!(gs[4], GroupType::Open as u8);
        assert_eq!(gs[5], 1);
    }
}
