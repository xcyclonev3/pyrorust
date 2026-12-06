use pyrorust::ClientConfig;

fn configs() {
    // ANCHOR: file
    // sessions/my_account.session
    let mut config = ClientConfig::new("my_account", 12345, "0123456789abcdef0123456789abcdef");
    config.workdir = "sessions".into();
    // ANCHOR_END: file

    // ANCHOR: memory
    let mut config = ClientConfig::new("my_account", 12345, "0123456789abcdef0123456789abcdef");
    config.in_memory = true;
    // ANCHOR_END: memory
    let _ = config;
}
