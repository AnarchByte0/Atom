use atom_sfu::{SfuConfig, SfuServer};
use std::env;
use std::net::SocketAddr;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let mut bind_addr: SocketAddr = "0.0.0.0:24455".parse().expect("valid default bind addr");
    let mut max_speakers: usize = 12;
    let mut max_player_kbps: u32 = 400;
    let mut max_server_mbps: u32 = 50;

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--bind" => {
                if let Some(val) = args.next() {
                    bind_addr = val.parse().expect("invalid --bind socket address");
                }
            }
            "--max-speakers" => {
                if let Some(val) = args.next() {
                    max_speakers = val.parse().expect("invalid --max-speakers integer");
                }
            }
            "--max-player-kbps" => {
                if let Some(val) = args.next() {
                    max_player_kbps = val.parse().expect("invalid --max-player-kbps integer");
                }
            }
            "--max-server-mbps" => {
                if let Some(val) = args.next() {
                    max_server_mbps = val.parse().expect("invalid --max-server-mbps integer");
                }
            }
            _ => {}
        }
    }

    let cfg = SfuConfig {
        bind_addr,
        max_speakers_per_viewer: max_speakers,
        max_player_bitrate_kbps: max_player_kbps,
        max_server_bitrate_mbps: max_server_mbps,
        ..SfuConfig::default()
    };

    let server = SfuServer::bind(cfg).await?;
    println!(
        "[atom-sfu-daemon] listening on {} (max_speakers={max_speakers}, player_cap={max_player_kbps}kbps, server_cap={max_server_mbps}Mbps)",
        server.local_addr()?
    );
    server.run().await;
    Ok(())
}
