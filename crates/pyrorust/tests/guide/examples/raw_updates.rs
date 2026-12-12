// ANCHOR: all
use pyrorust::{Client, ClientConfig, ClientError, ConsoleLogin, Handler, RawUpdate};
use pyrorust_tl::enums::Update;

async fn raw(_client: Client, raw: RawUpdate) -> Result<(), pyrorust::HandlerError> {
    match &raw.update {
        Update::UpdateUserTyping(typing) => println!("user {} is typing", typing.user_id),
        other => println!("{other:?}"),
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), ClientError> {
    let client = Client::new(ClientConfig::new(
        "my_account",
        12345,
        "0123456789abcdef0123456789abcdef",
    ));
    client.add_handler(Handler::raw_update(raw), 0);

    client.start_with_login(&ConsoleLogin).await?;
    pyrorust::idle().await;
    client.stop().await;
    Ok(())
}
// ANCHOR_END: all
