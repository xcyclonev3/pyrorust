use std::time::Duration;

use pyrorust::{Client, ClientError, SendOptions};

// ANCHOR: interval
/// Sends a report to Saved Messages every hour, for as long as the program runs.
fn report_every_hour(client: &Client) -> tokio::task::JoinHandle<()> {
    let client = client.clone();
    tokio::spawn(async move {
        let mut every_hour = tokio::time::interval(Duration::from_secs(60 * 60));
        loop {
            every_hour.tick().await;
            let sent = client
                .send_message("me", "Still running.", SendOptions::default())
                .await;
            if let Err(error) = sent {
                eprintln!("report failed: {error}");
            }
        }
    })
}
// ANCHOR_END: interval

async fn run(client: &Client) -> Result<(), ClientError> {
    // ANCHOR: run
    client.start().await?;
    let reports = report_every_hour(client);
    pyrorust::idle().await;
    reports.abort();
    client.stop().await;
    // ANCHOR_END: run
    Ok(())
}

async fn scheduled(client: &Client) -> Result<(), ClientError> {
    // ANCHOR: server
    // Telegram keeps the message and sends it in an hour, even if this program has stopped.
    let in_an_hour = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| ClientError::Io(e.to_string()))?
        .as_secs()
        + 60 * 60;
    let options = SendOptions {
        schedule_date: Some(i32::try_from(in_an_hour).unwrap_or(i32::MAX)),
        ..Default::default()
    };
    client
        .send_message("me", "Time for a break.", options)
        .await?;
    // ANCHOR_END: server
    Ok(())
}
