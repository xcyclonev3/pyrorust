//! To-do lists (checklists).

use std::collections::HashMap;

use pyrorust_tl::{enums, types};

use crate::types::{MessageEntity, User};

fn title(t: &enums::TextWithEntities) -> (String, Vec<MessageEntity>) {
    let enums::TextWithEntities::TextWithEntities(t) = t;
    (
        t.text.clone(),
        t.entities.iter().map(MessageEntity::from_raw).collect(),
    )
}

/// A to-do list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TodoList {
    /// Its title.
    pub title: String,
    /// The entities of the title.
    pub entities: Vec<MessageEntity>,
    /// Its tasks.
    pub tasks: Vec<TodoTask>,
    /// Others can add tasks.
    pub can_append: bool,
    /// Others can mark tasks as done.
    pub can_complete: bool,
}

impl TodoList {
    /// The to-do list of a messageMediaToDo.
    pub fn from_raw(media: &types::MessageMediaToDo, users: &HashMap<i64, enums::User>) -> Self {
        let enums::TodoList::TodoList(list) = &media.todo;
        let (title, entities) = title(&list.title);
        let completions: HashMap<i32, &types::TodoCompletion> = media
            .completions
            .iter()
            .flatten()
            .map(|enums::TodoCompletion::TodoCompletion(c)| (c.id, &**c))
            .collect();
        TodoList {
            title,
            entities,
            tasks: list
                .list
                .iter()
                .map(|item| TodoTask::from_raw(item, users, &completions))
                .collect(),
            can_append: list.others_can_append,
            can_complete: list.others_can_complete,
        }
    }
}

/// A task of a to-do list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TodoTask {
    /// Its id, unique in its list.
    pub id: i32,
    /// Its title.
    pub title: String,
    /// The entities of the title.
    pub entities: Vec<MessageEntity>,
    /// It's done.
    pub is_completed: bool,
    /// The user who marked it as done (`None` for a channel, or without
    /// the user).
    pub completed_by: Option<Box<User>>,
    /// When it was marked as done (Unix time).
    pub complete_date: Option<i32>,
}

impl TodoTask {
    /// With the list's completions by task id.
    pub(crate) fn from_raw(
        item: &enums::TodoItem,
        users: &HashMap<i64, enums::User>,
        completions: &HashMap<i32, &types::TodoCompletion>,
    ) -> Self {
        let enums::TodoItem::TodoItem(item) = item;
        let (title, entities) = title(&item.title);
        let completion = completions.get(&item.id);
        TodoTask {
            id: item.id,
            title,
            entities,
            is_completed: completion.is_some(),
            completed_by: completion
                .and_then(|c| match &c.completed_by {
                    enums::Peer::PeerUser(p) => users.get(&p.user_id),
                    _ => None,
                })
                .and_then(User::from_raw)
                .map(Box::new),
            complete_date: completion.map(|c| c.date),
        }
    }
}

/// The service message of tasks added to a to-do list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TodoTasksAdded {
    /// The added tasks.
    pub tasks: Vec<TodoTask>,
}

/// The service message of tasks marked as done.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TodoTasksCompleted {
    /// The ids of the tasks.
    pub ids: Vec<i32>,
}

/// The service message of tasks marked as not done.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TodoTasksIncompleted {
    /// The ids of the tasks.
    pub ids: Vec<i32>,
}

/// A task to send.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InputTodoTask {
    /// Its title (parsed with the method's parse mode unless `entities`).
    pub title: String,
    /// The entities of the title instead of parsing.
    pub entities: Option<Vec<MessageEntity>>,
    /// Its id, positive and unique in the list; by default tasks are
    /// numbered in order after the largest id given. An edited list keeps a
    /// task's completion with its id.
    pub id: Option<i32>,
}

impl InputTodoTask {
    /// A task with this title.
    pub fn new(title: impl Into<String>) -> Self {
        InputTodoTask {
            title: title.into(),
            ..InputTodoTask::default()
        }
    }
}

/// A task of [`Client::edit_message_checklist`](crate::Client::edit_message_checklist): a new one, or
/// one of the list kept as it is (a kept task's title isn't parsed).
#[derive(Debug, Clone, PartialEq)]
pub enum ChecklistTask {
    /// A new or changed task.
    New(InputTodoTask),
    /// A task of the list, kept.
    Kept(TodoTask),
}

impl From<InputTodoTask> for ChecklistTask {
    fn from(t: InputTodoTask) -> Self {
        ChecklistTask::New(t)
    }
}

impl From<TodoTask> for ChecklistTask {
    fn from(t: TodoTask) -> Self {
        ChecklistTask::Kept(t)
    }
}
