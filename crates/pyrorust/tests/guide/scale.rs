use pyrorust::{Client, ClientConfig, ClientError};

// ANCHOR: config
fn account_config(name: &str, api_id: i32, api_hash: &str) -> ClientConfig {
    let mut config = ClientConfig::new(name, api_id, api_hash);
    config.workdir = "sessions".into();
    // Updates handled at the same time, per account.
    config.workers = 2;
    // Messages kept for replies and edits, per account.
    config.max_message_cache_size = 500;
    config
}
// ANCHOR_END: config

// ANCHOR: start
use std::sync::Arc;

use tokio::sync::Semaphore;
use tokio::task::JoinSet;

/// Starts every account, at most 20 at a time; the accounts that fail are logged and left out.
async fn start_all(configs: Vec<ClientConfig>) -> Vec<Client> {
    let gate = Arc::new(Semaphore::new(20));
    let mut starts = JoinSet::new();
    for config in configs {
        let gate = gate.clone();
        starts.spawn(async move {
            let name = config.name.clone();
            let _turn = gate.acquire_owned().await;
            let client = Client::new(config);
            match client.start().await {
                Ok(_) => Some(client),
                Err(error) => {
                    eprintln!("{name}: {error}");
                    None
                }
            }
        });
    }
    let mut clients = Vec::new();
    while let Some(started) = starts.join_next().await {
        if let Ok(Some(client)) = started {
            clients.push(client);
        }
    }
    clients
}

/// Stops every account, all at once.
async fn stop_all(clients: Vec<Client>) {
    let mut stops = JoinSet::new();
    for client in clients {
        stops.spawn(async move { client.stop().await });
    }
    while stops.join_next().await.is_some() {}
}
// ANCHOR_END: start

async fn run(configs: Vec<ClientConfig>) -> Result<(), ClientError> {
    // ANCHOR: run
    let clients = start_all(configs).await;
    pyrorust::idle().await;
    stop_all(clients).await;
    // ANCHOR_END: run
    Ok(())
}
