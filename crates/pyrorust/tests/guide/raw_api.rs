use pyrorust::{Client, ClientError};

async fn calls(client: &Client) -> Result<(), ClientError> {
    // ANCHOR: invoke
    use pyrorust_tl::{enums, functions, types};

    let enums::Config::Config(config) = client.invoke(&functions::help::GetConfig {}).await?;
    println!("this data center is {}", config.this_dc);
    // ANCHOR_END: invoke

    // ANCHOR: peer
    let peer = client.resolve_peer("telegram").await?;
    let enums::messages::ChatFull::ChatFull(full) = match peer {
        enums::InputPeer::InputPeerChannel(channel) => {
            let channel = types::InputChannel {
                channel_id: channel.channel_id,
                access_hash: channel.access_hash,
            }
            .into();
            client
                .invoke(&functions::channels::GetFullChannel { channel })
                .await?
        }
        _ => return Ok(()),
    };
    if let enums::ChatFull::ChannelFull(channel) = full.full_chat {
        println!("{:?} subscribers", channel.participants_count);
    }
    // ANCHOR_END: peer
    Ok(())
}
