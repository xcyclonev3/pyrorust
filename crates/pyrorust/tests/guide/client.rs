use pyrorust::{Client, ClientConfig, ClientError};

async fn lifecycle(config: ClientConfig) -> Result<(), ClientError> {
    // ANCHOR: lifecycle
    let client = Client::new(config);
    client.start().await?; // connect, log in if needed, start receiving updates
                           // ... add handlers, call methods ...
    pyrorust::idle().await; // wait for Ctrl+C, SIGTERM or SIGABRT
    client.stop().await; // handle what is queued, disconnect, save the session
                         // ANCHOR_END: lifecycle
    Ok(())
}

async fn run(client: Client) -> Result<(), ClientError> {
    // ANCHOR: run
    client.run().await?; // start, idle, stop
                         // ANCHOR_END: run
    Ok(())
}

async fn compose(bot: Client, user: Client) -> Result<(), ClientError> {
    // ANCHOR: compose
    pyrorust::compose(&[bot, user], false).await?;
    // ANCHOR_END: compose
    Ok(())
}

async fn raw(client: &Client) -> Result<(), ClientError> {
    // ANCHOR: raw
    use pyrorust_tl::{enums, functions};

    let enums::Config::Config(config) = client.invoke(&functions::help::GetConfig {}).await?;
    println!("this data center is {}", config.this_dc);
    // ANCHOR_END: raw
    Ok(())
}
