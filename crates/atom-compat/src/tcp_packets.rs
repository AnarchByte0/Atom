//! Pure-Rust Minecraft `FriendlyByteBuf` reader and Simple Voice Chat TCP packet decoders.

/// Zero-allocation big-endian reader matching Minecraft's Netty `FriendlyByteBuf`.
pub struct McBufReader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> McBufReader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    pub fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    pub fn read_u8(&mut self) -> Option<u8> {
        let b = *self.buf.get(self.pos)?;
        self.pos += 1;
        Some(b)
    }

    pub fn read_bool(&mut self) -> Option<bool> {
        Some(self.read_u8()? != 0)
    }

    pub fn read_i32_be(&mut self) -> Option<i32> {
        let end = self.pos.checked_add(4)?;
        let bytes: [u8; 4] = self.buf.get(self.pos..end)?.try_into().ok()?;
        self.pos = end;
        Some(i32::from_be_bytes(bytes))
    }

    pub fn read_f64_be(&mut self) -> Option<f64> {
        let end = self.pos.checked_add(8)?;
        let bytes: [u8; 8] = self.buf.get(self.pos..end)?.try_into().ok()?;
        self.pos = end;
        Some(f64::from_be_bytes(bytes))
    }

    pub fn read_varint(&mut self) -> Option<i32> {
        let mut value = 0i32;
        let mut shift = 0u32;
        loop {
            if shift >= 32 {
                return None;
            }
            let b = self.read_u8()?;
            value |= ((b & 0x7F) as i32) << shift;
            if (b & 0x80) == 0 {
                return Some(value);
            }
            shift += 7;
        }
    }

    pub fn read_uuid(&mut self) -> Option<[u8; 16]> {
        let end = self.pos.checked_add(16)?;
        let bytes: [u8; 16] = self.buf.get(self.pos..end)?.try_into().ok()?;
        self.pos = end;
        Some(bytes)
    }

    pub fn read_string(&mut self, max_bytes: usize) -> Option<String> {
        let len = self.read_varint()?;
        if len < 0 || (len as usize) > max_bytes {
            return None;
        }
        let end = self.pos.checked_add(len as usize)?;
        let s = std::str::from_utf8(self.buf.get(self.pos..end)?).ok()?;
        self.pos = end;
        Some(s.to_string())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SvcSecretPacket {
    pub secret: [u8; 16],
    pub server_port: i32,
    pub player_uuid: [u8; 16],
    pub voice_chat_distance: f64,
    pub groups_enabled: bool,
    pub allow_recording: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SvcGroupPacket {
    pub id: [u8; 16],
    pub name: String,
    pub has_password: bool,
    pub persistent: bool,
    pub hidden: bool,
    pub group_type: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SvcPlayerState {
    pub disabled: bool,
    pub disconnected: bool,
    pub uuid: [u8; 16],
    pub name: String,
    pub group_id: Option<[u8; 16]>,
}

/// Decodes `voicechat:secret` TCP payload.
pub fn decode_svc_secret(data: &[u8]) -> Option<SvcSecretPacket> {
    let mut r = McBufReader::new(data);
    let secret = r.read_uuid()?;
    let server_port = r.read_i32_be()?;
    let player_uuid = r.read_uuid()?;
    let _codec = r.read_u8()?;
    let _mtu = r.read_i32_be()?;
    let voice_chat_distance = r.read_f64_be()?;
    let _keep_alive = r.read_i32_be()?;
    let groups_enabled = r.read_bool()?;
    let _voice_host = r.read_string(32767)?;
    let allow_recording = r.read_bool()?;
    Some(SvcSecretPacket {
        secret,
        server_port,
        player_uuid,
        voice_chat_distance,
        groups_enabled,
        allow_recording,
    })
}

/// Decodes `voicechat:add_group` TCP payload.
pub fn decode_svc_group(data: &[u8]) -> Option<SvcGroupPacket> {
    let mut r = McBufReader::new(data);
    let id = r.read_uuid()?;
    let name = r.read_string(512)?;
    let has_password = r.read_bool()?;
    let persistent = r.read_bool()?;
    let hidden = r.read_bool()?;
    let group_type = r.read_u8()?;
    Some(SvcGroupPacket {
        id,
        name,
        has_password,
        persistent,
        hidden,
        group_type,
    })
}

/// Decodes a single `voicechat:state` player entry.
pub fn decode_svc_player_state(data: &[u8]) -> Option<SvcPlayerState> {
    let mut r = McBufReader::new(data);
    let disabled = r.read_bool()?;
    let disconnected = r.read_bool()?;
    let uuid = r.read_uuid()?;
    let name = r.read_string(64)?;
    let has_group = r.read_bool()?;
    let group_id = if has_group { Some(r.read_uuid()?) } else { None };
    Some(SvcPlayerState {
        disabled,
        disconnected,
        uuid,
        name,
        group_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_varint(out: &mut Vec<u8>, mut v: i32) {
        loop {
            if (v & !0x7F) == 0 {
                out.push(v as u8);
                return;
            }
            out.push(((v & 0x7F) | 0x80) as u8);
            v = ((v as u32) >> 7) as i32;
        }
    }

    fn write_str(out: &mut Vec<u8>, s: &str) {
        write_varint(out, s.len() as i32);
        out.extend_from_slice(s.as_bytes());
    }

    #[test]
    fn decodes_svc_secret_group_and_state() {
        let mut sbuf = Vec::new();
        sbuf.extend_from_slice(&[1u8; 16]);
        sbuf.extend_from_slice(&24454i32.to_be_bytes());
        sbuf.extend_from_slice(&[2u8; 16]);
        sbuf.push(0); // codec
        sbuf.extend_from_slice(&1024i32.to_be_bytes());
        sbuf.extend_from_slice(&48.0f64.to_be_bytes());
        sbuf.extend_from_slice(&1000i32.to_be_bytes());
        sbuf.push(1); // groups enabled
        write_str(&mut sbuf, "");
        sbuf.push(1); // allow recording
        let secret = decode_svc_secret(&sbuf).expect("secret");
        assert_eq!(secret.server_port, 24454);
        assert_eq!(secret.voice_chat_distance, 48.0);
        assert!(secret.groups_enabled && secret.allow_recording);

        let mut gbuf = Vec::new();
        gbuf.extend_from_slice(&[9u8; 16]);
        write_str(&mut gbuf, "Squad");
        gbuf.extend_from_slice(&[1, 0, 0, 2]);
        let grp = decode_svc_group(&gbuf).expect("group");
        assert_eq!(grp.name, "Squad");
        assert!(grp.has_password);
        assert_eq!(grp.group_type, 2);

        let mut pbuf = Vec::new();
        pbuf.extend_from_slice(&[0, 0]);
        pbuf.extend_from_slice(&[7u8; 16]);
        write_str(&mut pbuf, "Steve");
        pbuf.push(1);
        pbuf.extend_from_slice(&[9u8; 16]);
        let st = decode_svc_player_state(&pbuf).expect("state");
        assert_eq!(st.name, "Steve");
        assert_eq!(st.group_id, Some([9u8; 16]));
    }
}
