//! To-do lists (pyrofork `methods/messages/send_todo.py`,
//! `add_task_to_todo.py`, `set_todo_tasks_completion.py` and
//! `edit_message_checklist.py`).

use pyrorust_tl::{enums, functions, types};

use crate::methods::media::SendMediaOptions;
use crate::methods::messages::{GetMessagesOptions, MessageIds};
use crate::parser::ParseMode;
use crate::types::{
    ChecklistTask, InlineKeyboardMarkup, InputTodoTask, Message, MessageEntity, ReplyMarkup,
};
use crate::{Client, ClientError, PeerRef, SendOptions};

/// Options of [`Client::send_todo`] (pyrofork's keyword arguments).
#[derive(Debug, Clone, Default)]
pub struct SendTodoOptions {
    /// Entities of the title instead of parsing.
    pub entities: Option<Vec<MessageEntity>>,
    /// Others can add tasks.
    pub can_append: bool,
    /// Others can mark tasks as done.
    pub can_complete: bool,
    /// Parse mode of the title, the tasks and the quote (the client's when
    /// `None`).
    pub parse_mode: Option<ParseMode>,
    /// Send silently.
    pub disable_notification: bool,
    /// Send in this forum topic / thread.
    pub message_thread_id: Option<i32>,
    /// Send on behalf of this business connection.
    pub business_connection_id: Option<String>,
    /// Reply to this message.
    pub reply_to_message_id: Option<i32>,
    /// The chat of the replied message, when it is another chat.
    pub reply_to_chat_id: Option<PeerRef>,
    /// Quote this part of the replied message.
    pub quote_text: Option<String>,
    /// Entities of the quote instead of parsing.
    pub quote_entities: Option<Vec<MessageEntity>>,
    /// Schedule for this unix time.
    pub schedule_date: Option<i32>,
    /// Protect from forwarding and saving.
    pub protect_content: bool,
    /// Pay for sending above the free broadcast limit (bots).
    pub allow_paid_broadcast: bool,
    /// A message effect (private chats).
    pub message_effect_id: Option<i64>,
    /// A keyboard.
    pub reply_markup: Option<ReplyMarkup>,
    /// Parse mode of the quote (`parse_mode` when `None`).
    pub quote_parse_mode: Option<ParseMode>,
}

/// Options of [`Client::edit_message_checklist`] (pyrofork's keyword
/// arguments).
#[derive(Debug, Clone, Default)]
pub struct EditChecklistOptions {
    /// Entities of the title instead of parsing.
    pub entities: Option<Vec<MessageEntity>>,
    /// Others can add tasks.
    pub can_append: bool,
    /// Others can mark tasks as done.
    pub can_complete: bool,
    /// Parse mode of the title and the new tasks (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// The new inline keyboard.
    pub reply_markup: Option<InlineKeyboardMarkup>,
    /// Edits on behalf of a business connection.
    pub business_connection_id: Option<String>,
}

impl Client {
    /// pyrofork `utils.parse_text_entities` into a textWithEntities: the
    /// entities given (unless none or empty), else the parsed text.
    fn text_with_entities(
        &self,
        text: &str,
        parse_mode: Option<ParseMode>,
        entities: Option<&[MessageEntity]>,
    ) -> Result<enums::TextWithEntities, ClientError> {
        let (text, entities) = self.parse_text(
            text,
            &SendOptions {
                parse_mode,
                entities: entities.filter(|e| !e.is_empty()).map(<[_]>::to_vec),
                ..SendOptions::default()
            },
        )?;
        Ok(types::TextWithEntities {
            text,
            entities: entities.unwrap_or_default(),
        }
        .into())
    }

    fn todo_item(
        &self,
        id: i32,
        title: &str,
        parse_mode: Option<ParseMode>,
        entities: Option<&[MessageEntity]>,
    ) -> Result<enums::TodoItem, ClientError> {
        Ok(types::TodoItem {
            id,
            title: self.text_with_entities(title, parse_mode, entities)?,
        }
        .into())
    }

    /// Sends a to-do list (pyrofork `send_todo`). A task without an id (or
    /// with 0) is numbered after the largest id given.
    pub async fn send_todo(
        &self,
        chat: impl Into<PeerRef>,
        title: &str,
        tasks: &[InputTodoTask],
        o: SendTodoOptions,
    ) -> Result<Message, ClientError> {
        let title = self.text_with_entities(title, o.parse_mode, o.entities.as_deref())?;
        let mut last_id = tasks
            .iter()
            .filter_map(|t| t.id.filter(|id| *id != 0))
            .max()
            .unwrap_or(0);
        let mut list = Vec::with_capacity(tasks.len());
        for task in tasks {
            let id = match task.id.filter(|id| *id != 0) {
                Some(id) => id,
                None => {
                    last_id += 1;
                    last_id
                }
            };
            list.push(self.todo_item(id, &task.title, o.parse_mode, task.entities.as_deref())?);
        }
        let media = types::InputMediaTodo {
            todo: types::TodoList {
                others_can_append: o.can_append,
                others_can_complete: o.can_complete,
                title,
                list,
            }
            .into(),
        };
        let send = SendMediaOptions {
            parse_mode: o.parse_mode,
            quote_parse_mode: o.quote_parse_mode,
            disable_notification: o.disable_notification,
            message_thread_id: o.message_thread_id,
            business_connection_id: o.business_connection_id,
            reply_to_message_id: o.reply_to_message_id,
            reply_to_chat_id: o.reply_to_chat_id,
            quote_text: o.quote_text,
            quote_entities: o.quote_entities,
            schedule_date: o.schedule_date,
            protect_content: o.protect_content,
            allow_paid_broadcast: o.allow_paid_broadcast,
            message_effect_id: o.message_effect_id,
            reply_markup: o.reply_markup,
            ..SendMediaOptions::default()
        };
        let peer = self.resolve_peer(chat).await?;
        self.send_media_request(peer, media.into(), None, &send)
            .await
    }

    /// Adds tasks to the to-do list of a message (pyrofork
    /// `add_task_to_todo`): it's read first, and the tasks are numbered
    /// after its largest id (their own ids aren't used, as pyrofork's). A
    /// message without a to-do list is `InvalidArgument`. The service
    /// message is read as pyrofork's `Message._parse`; `None` without one.
    pub async fn add_task_to_todo(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        tasks: &[InputTodoTask],
        parse_mode: Option<ParseMode>,
    ) -> Result<Option<Message>, ClientError> {
        let chat = chat.into();
        let message = self
            .get_messages(
                chat.clone(),
                MessageIds::Ids(vec![message_id]),
                GetMessagesOptions::default(),
            )
            .await?
            .into_iter()
            .next();
        let todo = message
            .and_then(|m| m.todo)
            .ok_or(ClientError::InvalidArgument(
                "The message has no to-do list.",
            ))?;
        let last = todo.tasks.iter().map(|t| t.id).max().unwrap_or(0);
        let mut list = Vec::with_capacity(tasks.len());
        for (task, id) in tasks.iter().zip(last + 1..) {
            list.push(self.todo_item(id, &task.title, parse_mode, task.entities.as_deref())?);
        }
        let updates = self
            .invoke(&functions::messages::AppendTodoList {
                peer: self.resolve_peer(chat).await?,
                msg_id: message_id,
                list,
            })
            .await?;
        self.message_from_updates(&updates, false).await
    }

    /// Marks tasks of the to-do list of a message as done or not done
    /// (pyrofork `set_todo_tasks_completion`); with neither, it's
    /// `InvalidArgument`. The service message is read as pyrofork's
    /// `Message._parse`; `None` without one.
    pub async fn set_todo_tasks_completion(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        completed_ids: &[i32],
        incompleted_ids: &[i32],
    ) -> Result<Option<Message>, ClientError> {
        if completed_ids.is_empty() && incompleted_ids.is_empty() {
            return Err(ClientError::InvalidArgument(
                "At least one of completed_ids or incompleted_ids must be provided.",
            ));
        }
        let updates = self
            .invoke(&functions::messages::ToggleTodoCompleted {
                peer: self.resolve_peer(chat).await?,
                msg_id: message_id,
                completed: completed_ids.to_vec(),
                incompleted: incompleted_ids.to_vec(),
            })
            .await?;
        self.message_from_updates(&updates, false).await
    }

    /// Replaces the to-do list of a message (pyrofork
    /// `edit_message_checklist`): a task without an id is numbered after the
    /// largest id given; a kept task ([`ChecklistTask::Kept`]) keeps its
    /// title and entities unparsed. The edited message is read as
    /// pyrofork's `Message._parse`; `None` without one.
    pub async fn edit_message_checklist(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        title: &str,
        tasks: Vec<ChecklistTask>,
        o: EditChecklistOptions,
    ) -> Result<Option<Message>, ClientError> {
        let ids: Vec<Option<i32>> = tasks
            .iter()
            .map(|t| match t {
                ChecklistTask::New(t) => t.id,
                ChecklistTask::Kept(t) => Some(t.id),
            })
            .collect();
        let mut last_id = ids.iter().flatten().copied().max().unwrap_or(0);
        let mut list = Vec::with_capacity(tasks.len());
        for (task, id) in tasks.iter().zip(ids) {
            let id = id.unwrap_or_else(|| {
                last_id += 1;
                last_id
            });
            list.push(match task {
                ChecklistTask::New(t) => {
                    self.todo_item(id, &t.title, o.parse_mode, t.entities.as_deref())?
                }
                ChecklistTask::Kept(t) => {
                    self.todo_item(id, &t.title, Some(ParseMode::Disabled), Some(&t.entities))?
                }
            });
        }
        let media = types::InputMediaTodo {
            todo: types::TodoList {
                others_can_append: o.can_append,
                others_can_complete: o.can_complete,
                title: self.text_with_entities(title, o.parse_mode, o.entities.as_deref())?,
                list,
            }
            .into(),
        };
        self.edit_raw_media(
            chat.into(),
            message_id,
            media.into(),
            o.reply_markup,
            o.business_connection_id.as_deref(),
        )
        .await
    }
}
