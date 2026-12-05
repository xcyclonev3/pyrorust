//! Bot commands and their scopes (pyrofork `types/bots_and_keyboards/bot_command.py`
//! and `bot_command_scope*.py`).

use pyrorust_tl::{enums, types};

use crate::PeerRef;

/// A command of a bot (pyrofork `BotCommand`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotCommand {
    /// The command, without the slash (1-32 characters: a-z, 0-9 and
    /// underscores).
    pub command: String,
    /// Its description (1-256 characters).
    pub description: String,
    /// Its messages are ephemeral.
    pub is_ephemeral: bool,
}

impl BotCommand {
    /// A command with its description.
    pub fn new(command: impl Into<String>, description: impl Into<String>) -> Self {
        BotCommand {
            command: command.into(),
            description: description.into(),
            is_ephemeral: false,
        }
    }

    /// pyrofork `BotCommand.write`.
    pub fn to_raw(&self) -> enums::BotCommand {
        types::BotCommand {
            ephemeral: self.is_ephemeral,
            command: self.command.clone(),
            description: self.description.clone(),
        }
        .into()
    }

    /// pyrofork `BotCommand.read`.
    pub fn from_raw(command: &enums::BotCommand) -> Self {
        let enums::BotCommand::BotCommand(c) = command;
        BotCommand {
            command: c.command.clone(),
            description: c.description.clone(),
            is_ephemeral: c.ephemeral,
        }
    }
}

/// Where the commands of a bot are shown (pyrofork's `BotCommandScope`
/// classes).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum BotCommandScope {
    /// Everywhere no narrower scope applies (`BotCommandScopeDefault`).
    #[default]
    Default,
    /// Every private chat (`BotCommandScopeAllPrivateChats`).
    AllPrivateChats,
    /// Every group and supergroup (`BotCommandScopeAllGroupChats`).
    AllGroupChats,
    /// The administrators of every group and supergroup
    /// (`BotCommandScopeAllChatAdministrators`).
    AllChatAdministrators,
    /// One chat (`BotCommandScopeChat`).
    Chat {
        /// The chat.
        chat_id: PeerRef,
    },
    /// The administrators of one group or supergroup
    /// (`BotCommandScopeChatAdministrators`).
    ChatAdministrators {
        /// The group or supergroup.
        chat_id: PeerRef,
    },
    /// One member of a group or supergroup (`BotCommandScopeChatMember`).
    ChatMember {
        /// The group or supergroup.
        chat_id: PeerRef,
        /// The member.
        user_id: PeerRef,
    },
}
