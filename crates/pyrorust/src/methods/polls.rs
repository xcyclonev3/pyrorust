//! Polls (pyrofork `send_poll`, `vote_poll`, `stop_poll`, `add_poll_option`,
//! `delete_poll_option`, `get_poll_vote_statistics`, `get_unread_poll_votes`
//! and `read_all_chat_poll_votes`).

use std::collections::HashMap;

use pyrorust_tl::{enums, functions, types};

use crate::client::random_id;
use crate::methods::media::SendMediaOptions;
use crate::methods::messages::{GetMessagesOptions, MessageIds, RawMessages};
use crate::parser::ParseMode;
use crate::types::{
    InputMedia, InputPollOption, Message, MessageEntity, Poll, PollType, PollVoteStatistics,
    ReplyMarkup, StatisticalGraph,
};
use crate::{Client, ClientError, PeerRef, SendOptions};

/// Options of [`Client::send_poll`] (pyrofork's defaults).
#[derive(Clone)]
pub struct SendPollOptions {
    /// Entities of the question instead of parsing.
    pub question_entities: Option<Vec<MessageEntity>>,
    /// Parse mode of the question (the client's when `None`).
    pub question_parse_mode: Option<ParseMode>,
    /// Voters are not shown (default `true`).
    pub is_anonymous: bool,
    /// Regular (default) or quiz.
    pub kind: PollType,
    /// More than one answer allowed.
    pub allows_multiple_answers: bool,
    /// The correct option of a quiz.
    pub correct_option_id: Option<i32>,
    /// The correct options of a quiz (before `correct_option_id`).
    pub correct_option_ids: Option<Vec<i32>>,
    /// The explanation of a quiz.
    pub explanation: Option<String>,
    /// Parse mode of the explanation.
    pub explanation_parse_mode: Option<ParseMode>,
    /// Entities of the explanation instead of parsing.
    pub explanation_entities: Option<Vec<MessageEntity>>,
    /// The media of the explanation of a quiz.
    pub explanation_media: Option<InputMedia>,
    /// Seconds it stays open.
    pub open_period: Option<i32>,
    /// When it closes (unix time).
    pub close_date: Option<i32>,
    /// Send it closed.
    pub is_closed: bool,
    /// The text of the poll message.
    pub description: Option<String>,
    /// Parse mode of the description.
    pub description_parse_mode: Option<ParseMode>,
    /// Entities of the description instead of parsing.
    pub description_entities: Option<Vec<MessageEntity>>,
    /// The media of the poll.
    pub media: Option<InputMedia>,
    /// `Some(false)` forbids changing votes.
    pub allows_revoting: Option<bool>,
    /// Voters can add options.
    pub allow_adding_options: bool,
    /// Show the options shuffled.
    pub shuffle_options: bool,
    /// Hide the results until it closes.
    pub hide_results_until_closes: bool,
    /// Only members of the chat can vote.
    pub members_only: bool,
    /// The countries whose users can vote.
    pub country_codes: Option<Vec<String>>,
    /// Send silently.
    pub disable_notification: bool,
    /// Protect from forwarding and saving.
    pub protect_content: bool,
    /// Pay for sending above the free broadcast limit (bots).
    pub allow_paid_broadcast: bool,
    /// Reply in this forum topic / thread.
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
    /// Parse mode of the quote.
    pub parse_mode: Option<ParseMode>,
    /// Schedule for this unix time.
    pub schedule_date: Option<i32>,
    /// A message effect (private chats).
    pub message_effect_id: Option<i64>,
    /// A keyboard.
    pub reply_markup: Option<ReplyMarkup>,
}

impl Default for SendPollOptions {
    fn default() -> Self {
        SendPollOptions {
            question_entities: None,
            question_parse_mode: None,
            is_anonymous: true,
            kind: PollType::Regular,
            allows_multiple_answers: false,
            correct_option_id: None,
            correct_option_ids: None,
            explanation: None,
            explanation_parse_mode: None,
            explanation_entities: None,
            explanation_media: None,
            open_period: None,
            close_date: None,
            is_closed: false,
            description: None,
            description_parse_mode: None,
            description_entities: None,
            media: None,
            allows_revoting: None,
            allow_adding_options: false,
            shuffle_options: false,
            hide_results_until_closes: false,
            members_only: false,
            country_codes: None,
            disable_notification: false,
            protect_content: false,
            allow_paid_broadcast: false,
            message_thread_id: None,
            business_connection_id: None,
            reply_to_message_id: None,
            reply_to_chat_id: None,
            quote_text: None,
            quote_entities: None,
            parse_mode: None,
            schedule_date: None,
            message_effect_id: None,
            reply_markup: None,
        }
    }
}

/// The poll of an answer's first update (pyrofork
/// `Poll._parse(client, r.updates[0], r.users)`).
fn poll_of_answer(answer: enums::Updates) -> Result<Poll, ClientError> {
    let (updates, users) = match answer {
        enums::Updates::Updates(u) => (u.updates, u.users),
        enums::Updates::UpdatesCombined(u) => (u.updates, u.users),
        _ => (Vec::new(), Vec::new()),
    };
    let users: HashMap<i64, enums::User> = users
        .into_iter()
        .map(|u| match &u {
            enums::User::User(x) => (x.id, u.clone()),
            enums::User::UserEmpty(x) => (x.id, u.clone()),
        })
        .collect();
    match updates.first() {
        Some(enums::Update::UpdateMessagePoll(u)) => Ok(Poll::from_update(u, &users)),
        _ => Err(ClientError::UnexpectedAnswer("no poll in the answer")),
    }
}

impl Client {
    /// The text and raw entities pyrofork's `utils.parse_text_entities` gives.
    fn poll_text(
        &self,
        text: &str,
        parse_mode: Option<ParseMode>,
        entities: Option<&[MessageEntity]>,
    ) -> Result<(String, Vec<enums::MessageEntity>), ClientError> {
        let (text, entities) = self.parse_text(
            text,
            &SendOptions {
                parse_mode,
                entities: entities.map(<[MessageEntity]>::to_vec),
                ..SendOptions::default()
            },
        )?;
        Ok((text, entities.unwrap_or_default()))
    }

    /// pyrofork `PollOption.write` with its media.
    async fn input_poll_answer(
        &self,
        peer: &enums::InputPeer,
        option: &InputPollOption,
    ) -> Result<enums::PollAnswer, ClientError> {
        let (text, entities) =
            self.poll_text(&option.text, option.parse_mode, option.entities.as_deref())?;
        Ok(types::InputPollAnswer {
            text: types::TextWithEntities { text, entities }.into(),
            media: self.poll_input_media(peer, option.media.as_ref()).await?,
        }
        .into())
    }

    /// The poll of a message (pyrofork reads it with get_messages).
    async fn message_poll(&self, chat: &PeerRef, message_id: i32) -> Result<Poll, ClientError> {
        self.get_messages(
            chat.clone(),
            MessageIds::Ids(vec![message_id]),
            GetMessagesOptions::default(),
        )
        .await?
        .into_iter()
        .next()
        .and_then(|m| m.poll)
        .map(|p| *p)
        .ok_or(ClientError::InvalidArgument("the message has no poll"))
    }

    /// Sends a poll (pyrofork `send_poll`). Only quizzes keep their correct
    /// options, explanation and explanation media, as TDLib.
    pub async fn send_poll(
        &self,
        chat: impl Into<PeerRef>,
        question: &str,
        options: Vec<InputPollOption>,
        o: SendPollOptions,
    ) -> Result<Message, ClientError> {
        let chat = chat.into();
        if o.explanation_entities
            .as_ref()
            .is_some_and(|e| !e.is_empty())
            && o.explanation.as_deref().is_none_or(str::is_empty)
        {
            return Err(ClientError::InvalidArgument(
                "explanation_entities can't be passed without explanation",
            ));
        }
        let is_quiz = o.kind == PollType::Quiz;
        let (solution, solution_entities) = self.poll_text(
            o.explanation.as_deref().unwrap_or(""),
            o.explanation_parse_mode,
            o.explanation_entities.as_deref(),
        )?;
        let (question, question_entities) = self.poll_text(
            question,
            o.question_parse_mode,
            o.question_entities.as_deref(),
        )?;
        let peer = self.resolve_peer(chat).await?;
        let mut answers = Vec::with_capacity(options.len());
        for option in &options {
            answers.push(self.input_poll_answer(&peer, option).await?);
        }
        let correct = o
            .correct_option_ids
            .clone()
            .or_else(|| o.correct_option_id.map(|id| vec![id]))
            .filter(|_| is_quiz);
        let solution = Some(solution).filter(|s| is_quiz && !s.is_empty());
        let attached_media = self.poll_input_media(&peer, o.media.as_ref()).await?;
        let solution_media = match is_quiz {
            true => {
                self.poll_input_media(&peer, o.explanation_media.as_ref())
                    .await?
            }
            false => None,
        };
        let media = types::InputMediaPoll {
            poll: types::Poll {
                id: random_id(),
                closed: o.is_closed,
                public_voters: !o.is_anonymous,
                multiple_choice: o.allows_multiple_answers,
                quiz: is_quiz,
                open_answers: o.allow_adding_options,
                revoting_disabled: o.allows_revoting == Some(false),
                shuffle_answers: o.shuffle_options,
                hide_results_until_close: o.hide_results_until_closes,
                creator: false,
                subscribers_only: o.members_only,
                question: types::TextWithEntities {
                    text: question,
                    entities: question_entities,
                }
                .into(),
                answers,
                close_period: o.open_period,
                close_date: o.close_date,
                countries_iso2: o.country_codes.clone(),
                // Official clients send 0 for new polls.
                hash: 0,
            }
            .into(),
            correct_answers: correct,
            attached_media,
            solution_entities: solution.as_ref().map(|_| solution_entities),
            solution,
            solution_media,
        };
        // The poll's description is the text of the poll message.
        let send = SendMediaOptions {
            caption: o.description.clone(),
            parse_mode: o.description_parse_mode,
            caption_entities: o.description_entities.clone(),
            quote_parse_mode: Some(o.parse_mode.unwrap_or(self.inner.config.parse_mode)),
            disable_notification: o.disable_notification,
            reply_to_message_id: o.reply_to_message_id,
            message_thread_id: o.message_thread_id,
            reply_to_chat_id: o.reply_to_chat_id.clone(),
            quote_text: o.quote_text.clone(),
            quote_entities: o.quote_entities.clone(),
            schedule_date: o.schedule_date,
            protect_content: o.protect_content,
            allow_paid_broadcast: o.allow_paid_broadcast,
            message_effect_id: o.message_effect_id,
            reply_markup: o.reply_markup.clone(),
            business_connection_id: o.business_connection_id.clone(),
            ..SendMediaOptions::default()
        };
        self.send_media_request(peer, media.into(), None, &send)
            .await
    }

    /// Votes in the poll of a message, for the options of these indexes
    /// (pyrofork `vote_poll`); no options retracts the vote.
    pub async fn vote_poll(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        options: &[usize],
    ) -> Result<Poll, ClientError> {
        let chat = chat.into();
        let poll = self.message_poll(&chat, message_id).await?;
        let data = options
            .iter()
            .map(|i| {
                poll.options
                    .get(*i)
                    .and_then(|o| o.data.clone())
                    .ok_or(ClientError::InvalidArgument("no such poll option"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let answer = self
            .invoke(&functions::messages::SendVote {
                peer: self.resolve_peer(chat).await?,
                msg_id: message_id,
                options: data,
            })
            .await?;
        poll_of_answer(answer)
    }

    /// Retracts the user's vote in the poll of a message (pyrofork
    /// `retract_vote`: one messages.sendVote without options, the poll not
    /// read first as [`Client::vote_poll`] does).
    pub async fn retract_vote(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
    ) -> Result<Poll, ClientError> {
        let answer = self
            .invoke(&functions::messages::SendVote {
                peer: self.resolve_peer(chat).await?,
                msg_id: message_id,
                options: vec![],
            })
            .await?;
        poll_of_answer(answer)
    }

    /// Closes the poll of a message (pyrofork `stop_poll`).
    pub async fn stop_poll(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        reply_markup: Option<ReplyMarkup>,
        business_connection_id: Option<&str>,
    ) -> Result<Poll, ClientError> {
        let chat = chat.into();
        let poll = self.message_poll(&chat, message_id).await?;
        let request = functions::messages::EditMessage {
            no_webpage: false,
            invert_media: false,
            peer: self.resolve_peer(chat).await?,
            id: message_id,
            message: None,
            media: Some(
                types::InputMediaPoll {
                    poll: types::Poll {
                        id: poll.id,
                        closed: true,
                        public_voters: false,
                        multiple_choice: false,
                        quiz: false,
                        open_answers: false,
                        revoting_disabled: false,
                        shuffle_answers: false,
                        hide_results_until_close: false,
                        creator: false,
                        subscribers_only: false,
                        question: types::TextWithEntities {
                            text: String::new(),
                            entities: vec![],
                        }
                        .into(),
                        answers: vec![],
                        close_period: None,
                        close_date: None,
                        countries_iso2: None,
                        // TDLib's StopPollQuery sends 0 as well.
                        hash: 0,
                    }
                    .into(),
                    correct_answers: None,
                    attached_media: None,
                    solution: None,
                    solution_entities: None,
                    solution_media: None,
                }
                .into(),
            ),
            reply_markup: self.reply_markup_to_raw(reply_markup.as_ref()).await?,
            entities: None,
            schedule_date: None,
            schedule_repeat_period: None,
            quick_reply_shortcut_id: None,
            rich_message: None,
        };
        let answer = self
            .invoke_through(business_connection_id, &request, None)
            .await?;
        poll_of_answer(answer)
    }

    /// Adds an option to a poll that takes them (pyrofork `add_poll_option`).
    pub async fn add_poll_option(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        option: impl Into<InputPollOption>,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let answer = self.input_poll_answer(&peer, &option.into()).await?;
        self.invoke(&functions::messages::AddPollAnswer {
            peer,
            msg_id: message_id,
            answer,
        })
        .await?;
        Ok(true)
    }

    /// Deletes an option of a poll, by its bytes (pyrofork
    /// `delete_poll_option`; a `PollOption`'s `data`).
    pub async fn delete_poll_option(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        option: &[u8],
    ) -> Result<bool, ClientError> {
        self.invoke(&functions::messages::DeletePollAnswer {
            peer: self.resolve_peer(chat).await?,
            msg_id: message_id,
            option: option.to_vec(),
        })
        .await?;
        Ok(true)
    }

    /// The vote statistics of a poll (pyrofork `get_poll_vote_statistics`).
    pub async fn get_poll_vote_statistics(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        is_dark: bool,
    ) -> Result<PollVoteStatistics, ClientError> {
        let enums::stats::PollStats::PollStats(stats) = self
            .invoke(&functions::stats::GetPollStats {
                dark: is_dark,
                peer: self.resolve_peer(chat).await?,
                msg_id: message_id,
            })
            .await?;
        Ok(PollVoteStatistics {
            vote_graph: StatisticalGraph::from_raw(&stats.votes_graph),
        })
    }

    /// The messages with poll votes the account hasn't seen, newest first, at
    /// most `limit` (0: all); pyrofork's generator `get_unread_poll_votes`,
    /// collected (D69).
    pub async fn get_unread_poll_votes(
        &self,
        chat: impl Into<PeerRef>,
        message_thread_id: Option<i32>,
        limit: i32,
    ) -> Result<Vec<Message>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let total = match limit.unsigned_abs() {
            0 => i32::MAX as usize,
            n => n as usize,
        };
        let page = total.min(100) as i32;
        let mut offset_id = 0;
        let mut out = Vec::new();
        loop {
            let raw = self
                .invoke_with_sleep_threshold(
                    &functions::messages::GetUnreadPollVotes {
                        peer: peer.clone(),
                        top_msg_id: message_thread_id,
                        offset_id,
                        add_offset: 0,
                        limit: page,
                        max_id: 0,
                        min_id: 0,
                    },
                    60,
                )
                .await?;
            let messages = self.parse_messages(RawMessages::from(raw), 0, 60).await?;
            let Some(last) = messages.last() else {
                return Ok(out);
            };
            offset_id = last.id;
            for message in messages {
                out.push(message);
                if out.len() >= total {
                    return Ok(out);
                }
            }
        }
    }

    /// Marks the poll votes of a chat as seen (pyrofork
    /// `read_all_chat_poll_votes`), repeating while Telegram has more.
    pub async fn read_all_chat_poll_votes(
        &self,
        chat: impl Into<PeerRef>,
        message_thread_id: Option<i32>,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        loop {
            let enums::messages::AffectedHistory::AffectedHistory(r) = self
                .invoke(&functions::messages::ReadPollVotes {
                    peer: peer.clone(),
                    top_msg_id: message_thread_id,
                })
                .await?;
            if r.offset == 0 {
                return Ok(true);
            }
        }
    }
}
