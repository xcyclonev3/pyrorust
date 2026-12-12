use pyrorust::{Client, ClientConfig, ClientError, Proxy, ProxyKind};

fn proxy() -> Client {
    // ANCHOR: proxy
    let mut config = ClientConfig::new("my_account", 12345, "0123456789abcdef0123456789abcdef");
    config.proxy = Some(Proxy {
        kind: ProxyKind::Socks5,
        host: "127.0.0.1".into(),
        port: 1080,
        username: Some("user".into()),
        password: Some("pass".into()),
    });
    let client = Client::new(config);
    // ANCHOR_END: proxy
    client
}

async fn test_servers() -> Result<(), ClientError> {
    // ANCHOR: test
    use pyrorust::StaticLogin;

    let mut config = ClientConfig::new("test_account", 12345, "0123456789abcdef0123456789abcdef");
    config.test_mode = true;
    config.in_memory = true;
    let client = Client::new(config);

    // On the test servers, +99966XYYYY numbers exist for anyone; their code is X five times.
    let answers = StaticLogin {
        phone_number: "+9996621234".into(),
        phone_code: "22222".into(),
        password: None,
    };
    client.start_with_login(&answers).await?;
    // ANCHOR_END: test
    client.stop().await;
    Ok(())
}
