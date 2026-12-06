use std::sync::Arc;

use pyrorust::file_id::FileId;
use pyrorust::types::Message;
use pyrorust::{Client, ClientError, DownloadOptions};

async fn download(client: &Client, message: &Message) -> Result<(), ClientError> {
    // ANCHOR: download
    // Into downloads/, under the file's own name or a generated one:
    let path = client
        .download_media(message, "downloads/", DownloadOptions::default())
        .await?;
    println!("saved to {}", path.display());

    // Under a name of your own, with progress:
    let options = DownloadOptions {
        progress: Some(Arc::new(|done, total| {
            println!("{done} of {total} bytes");
            true // false stops the download
        })),
        ..Default::default()
    };
    client
        .download_media(message, "media/video.mp4", options)
        .await?;
    // ANCHOR_END: download
    Ok(())
}

async fn stream(client: &Client, message: &Message) -> Result<(), ClientError> {
    // ANCHOR: stream
    let mut download = client.stream_media(message, 0, 0).await?;
    let mut size = 0;
    while let Some(chunk) = download.next_chunk().await? {
        size += chunk.len(); // chunks of up to 1 MiB, in order
    }
    println!("{size} bytes");
    // ANCHOR_END: stream
    Ok(())
}

fn file_ids(file_id: &str) -> Result<(), pyrorust::file_id::FileIdError> {
    // ANCHOR: file_id
    let decoded = FileId::decode(file_id)?;
    println!("{:?} on data center {}", decoded.file_type, decoded.dc_id);
    assert_eq!(decoded.encode(), file_id);
    // ANCHOR_END: file_id
    Ok(())
}
