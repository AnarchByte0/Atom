use atom_sfu::{SfuConfig, SfuServer};
use std::env;
use std::net::SocketAddr;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let mut bind_addr: SocketAddr = "0.0.0.0:24455".parse().expect("valid default bind addr");
    let mut max_speakers: usize = 12;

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
            _ => {}
        }
    }

    let cfg = SfuConfig {
        bind_addr,
        max_speakers_per_viewer: max_speakers,
        ..SfuConfig::default()
    };

    let server = SfuServer::bind(cfg).await?;
    println!(
        "[atom-sfu-daemon] listening on {} (max_speakers={max_speakers})",
        server.local_addr()?
    );
    server.run().await;
    Ok(())
}
