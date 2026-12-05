//! HTML widgets (pyrofork `methods/widgets`).

use pyrorust_tl::{enums, functions, types};

use crate::methods::inline_edit::{dc_id, unpack};
use crate::methods::media::SendMediaOptions;
use crate::types::Message;
use crate::{Client, ClientError, PeerRef};

/// The widget [`Client::send_widget`] sends (pyrofork `send_widget`'s own
/// keyword arguments).
#[derive(Debug, Clone, Default)]
pub struct WidgetOptions {
    /// Its width (Telegram's default when `None`).
    pub width: Option<i32>,
    /// Its height (Telegram's default when `None`).
    pub height: Option<i32>,
    /// The data every user sees.
    pub public_data: Option<String>,
    /// The data of this chat.
    pub chat_data: Option<String>,
    /// Whether it can send queries to the bot.
    pub allow_queries: bool,
    /// Whether it can be shared, by its id, in other chats.
    pub is_shared: bool,
}

impl Client {
    /// Sends an HTML widget (pyrofork `send_widget`). The caption, reply,
    /// schedule, protection, paid broadcast, effect, keyboard and business
    /// connection of `options` are used. An empty HTML is
    /// `InvalidArgument`.
    pub async fn send_widget(
        &self,
        chat: impl Into<PeerRef>,
        html: &str,
        widget: WidgetOptions,
        options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        if html.is_empty() {
            return Err(ClientError::InvalidArgument(
                "the HTML of the widget can't be empty",
            ));
        }
        let media = types::InputMediaWidget {
            allow_queries: widget.allow_queries,
            shared_widget: widget.is_shared,
            width: widget.width.unwrap_or(0),
            height: widget.height.unwrap_or(0),
            html: html.to_owned(),
            public_data: widget.public_data,
            chat_data: widget.chat_data,
        };
        self.send_widget_media(chat, media.into(), &options).await
    }

    /// Sends a shared widget by its id, with this chat's data (pyrofork
    /// `send_shared_widget`; `options` as [`Client::send_widget`]'s).
    pub async fn send_shared_widget(
        &self,
        chat: impl Into<PeerRef>,
        widget_id: i64,
        chat_data: Option<&str>,
        options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let media = types::InputMediaWidgetId {
            widget_id,
            chat_data: chat_data.map(str::to_owned),
        };
        self.send_widget_media(chat, media.into(), &options).await
    }

    /// pyrofork `send_widget_media`: messages.sendMedia of the widget.
    async fn send_widget_media(
        &self,
        chat: impl Into<PeerRef>,
        media: enums::InputMedia,
        options: &SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        self.send_media_request(peer, media, None, options).await
    }

    /// Changes the data of a widget message (pyrofork
    /// `edit_message_widget_data` with `chat_id` and `message_id`); `None`
    /// keeps each.
    pub async fn edit_message_widget_data(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        public_data: Option<&str>,
        chat_data: Option<&str>,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        self.invoke(&functions::messages::EditMessageWidgetData {
            peer,
            id: message_id,
            public_data: public_data.map(str::to_owned),
            chat_data: chat_data.map(str::to_owned),
        })
        .await?;
        Ok(true)
    }

    /// Changes the data of a widget sent in inline mode, on the inline
    /// message's data center (pyrofork `edit_message_widget_data` with
    /// `inline_message_id`); `None` keeps each.
    pub async fn edit_inline_widget_data(
        &self,
        inline_message_id: &str,
        public_data: Option<&str>,
        chat_data: Option<&str>,
    ) -> Result<bool, ClientError> {
        let id = unpack(inline_message_id)?;
        let request = functions::messages::EditInlineBotMessageWidgetData {
            id: id.clone(),
            public_data: public_data.map(str::to_owned),
            chat_data: chat_data.map(str::to_owned),
        };
        self.invoke_on_dc(dc_id(&id), &request).await
    }

    /// Changes the public data of a shared widget, everywhere it was sent
    /// (pyrofork `edit_shared_widget_data`).
    pub async fn edit_shared_widget_data(
        &self,
        widget_id: i64,
        public_data: &str,
        cache_time: Option<i32>,
    ) -> Result<bool, ClientError> {
        self.invoke(&functions::messages::EditWidgetData {
            widget_id,
            public_data: public_data.to_owned(),
            cache_time,
        })
        .await
    }

    /// Answers the query of a widget (pyrofork `answer_widget_query`).
    pub async fn answer_widget_query(
        &self,
        widget_query_id: i64,
        data: Option<&str>,
    ) -> Result<bool, ClientError> {
        self.invoke(&functions::messages::SetBotWidgetQueryAnswer {
            query_id: widget_query_id,
            result: data.map(str::to_owned),
        })
        .await
    }
}
