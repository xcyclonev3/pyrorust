use pyrorust::{Client, ClientError, SendOptions};

async fn handle(client: &Client) -> Result<(), ClientError> {
    // ANCHOR: rpc
    use pyrorust_errors::RpcErrorKind;

    match client
        .send_message("someone", "Hi!", SendOptions::default())
        .await
    {
        Ok(message) => println!("sent {}", message.id),
        Err(error) => match pyrorust::rpc_error(&error) {
            Some(rpc) if rpc.is(RpcErrorKind::FloodWait) => {
                println!("too fast: wait {} seconds", rpc.value.unwrap_or_default());
            }
            Some(rpc) if rpc.is(RpcErrorKind::UsernameNotOccupied) => {
                println!("nobody has that username");
            }
            Some(rpc) => println!("Telegram said {} {}", rpc.code, rpc.id),
            None => return Err(error),
        },
    }
    // ANCHOR_END: rpc
    Ok(())
}

fn threshold() {
    // ANCHOR: threshold
    let mut config =
        pyrorust::ClientConfig::new("my_account", 12345, "0123456789abcdef0123456789abcdef");
    config.sleep_threshold = 60; // wait out flood waits of up to a minute
                                 // ANCHOR_END: threshold
    let _ = config;
}
