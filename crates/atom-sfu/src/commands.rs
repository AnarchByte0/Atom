//! Shared `/atom` server command parser and dispatcher backed by `SessionManager`.

use crate::session::SessionManager;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandResult {
    pub ok: bool,
    pub message: String,
}

impl CommandResult {
    fn ok(msg: impl Into<String>) -> Self {
        Self {
            ok: true,
            message: msg.into(),
        }
    }

    fn err(msg: impl Into<String>) -> Self {
        Self {
            ok: false,
            message: msg.into(),
        }
    }
}

/// Executes a `/atom <subcommand...>` invocation against `mgr`.
pub fn execute_command(mgr: &mut SessionManager, caller_id: u16, args: &[&str]) -> CommandResult {
    let Some(&sub) = args.first() else {
        return CommandResult::err("Usage: /atom <status|broadcast|mute|unmute|zone>");
    };
    match sub.to_ascii_lowercase().as_str() {
        "status" => CommandResult::ok(format!(
            "Atom peers={} groups={} zones={}",
            mgr.peer_count(),
            mgr.group_count(),
            mgr.zone_count()
        )),
        "broadcast" => {
            let active = mgr.toggle_broadcast(caller_id);
            CommandResult::ok(if active {
                "Broadcast enabled"
            } else {
                "Broadcast disabled"
            })
        }
        "mute" => {
            let Some(target) = args.get(1).and_then(|s| s.parse::<u16>().ok()) else {
                return CommandResult::err("Usage: /atom mute <senderId>");
            };
            if mgr.set_muted(target, true) {
                CommandResult::ok(format!("Muted peer {target}"))
            } else {
                CommandResult::err(format!("Peer {target} not found"))
            }
        }
        "unmute" => {
            let Some(target) = args.get(1).and_then(|s| s.parse::<u16>().ok()) else {
                return CommandResult::err("Usage: /atom unmute <senderId>");
            };
            if mgr.set_muted(target, false) {
                CommandResult::ok(format!("Unmuted peer {target}"))
            } else {
                CommandResult::err(format!("Peer {target} not found"))
            }
        }
        "zone" => match args.get(1).map(|s| s.to_ascii_lowercase()).as_deref() {
            Some("add") => {
                let (Some(&name), Some(radius)) = (args.get(2), args.get(3).and_then(|s| s.parse::<f32>().ok())) else {
                    return CommandResult::err("Usage: /atom zone add <name> <radius>");
                };
                mgr.add_zone(name.to_string(), 0.0, 64.0, 0.0, radius);
                CommandResult::ok(format!("Zone '{name}' added (r={radius})"))
            }
            Some("remove") => {
                let Some(&name) = args.get(2) else {
                    return CommandResult::err("Usage: /atom zone remove <name>");
                };
                if mgr.remove_zone(name) {
                    CommandResult::ok(format!("Zone '{name}' removed"))
                } else {
                    CommandResult::err(format!("Zone '{name}' not found"))
                }
            }
            _ => CommandResult::err("Usage: /atom zone <add|remove> ..."),
        },
        _ => CommandResult::err("Usage: /atom <status|broadcast|mute|unmute|zone>"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executes_atom_subcommands() {
        let mut mgr = SessionManager::new();
        let a = mgr.join_player([1; 16], "Alice".into());

        assert!(execute_command(&mut mgr, a, &["status"]).message.contains("peers=1"));
        assert!(execute_command(&mut mgr, a, &["broadcast"]).message.contains("enabled"));
        assert!(execute_command(&mut mgr, a, &["mute", &a.to_string()]).ok);
        assert!(mgr.session(a).unwrap().muted);
        assert!(execute_command(&mut mgr, a, &["unmute", &a.to_string()]).ok);
        assert!(!mgr.session(a).unwrap().muted);
        assert!(execute_command(&mut mgr, a, &["zone", "add", "Stage", "64"]).ok);
        assert_eq!(mgr.zone_count(), 1);
        assert!(execute_command(&mut mgr, a, &["zone", "remove", "Stage"]).ok);
        assert_eq!(mgr.zone_count(), 0);
        assert!(!execute_command(&mut mgr, a, &["unknown"]).ok);
    }
}
