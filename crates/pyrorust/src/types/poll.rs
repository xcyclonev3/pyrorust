//! Polls (pyrofork `types.Poll` and `types.PollOption`).

use std::collections::HashMap;

use pyrorust_tl::{enums, types};

use crate::file_id::FileType;
use crate::types::{
    Animation, Audio, Chat, Document, DocumentInfo, DocumentMedia, Location, MessageEntity, Photo,
    PollType, Sticker, User, Venue, Video, Voice,
};

/// pyrofork `utils.timestamp_to_datetime`: no time for 0.
fn time(ts: Option<i32>) -> Option<i32> {
    ts.filter(|t| *t != 0)
}

fn entities(raw: &[enums::MessageEntity]) -> Vec<MessageEntity> {
    raw.iter().map(MessageEntity::from_raw).collect()
}

/// A media attached to a poll, to one of its options or to a quiz
/// explanation (pyrofork `Poll._parse_media`).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum PollMedia {
    /// A photo.
    Photo(Photo),
    /// A location.
    Location(Location),
    /// A venue.
    Venue(Venue),
    /// An animation.
    Animation(Animation),
    /// A sticker.
    Sticker(Sticker),
    /// A video (round videos included).
    Video(Video),
    /// A voice note.
    Voice(Voice),
    /// A music file.
    Audio(Audio),
    /// A general file.
    Document(Document),
}

impl PollMedia {
    /// pyrofork `Poll._parse_media`; link previews are not ported yet (D68).
    pub fn from_raw(media: &enums::MessageMedia) -> Option<PollMedia> {
        use enums::MessageMedia as M;
        match media {
            M::MessageMediaPhoto(p) => {
                let mut photo = Photo::from_raw(p.photo.as_ref()?, p.ttl_seconds)?;
                if let Some(enums::Document::Document(video)) = &p.video {
                    photo.live_video = Some(Video::live_from_raw(video, p.ttl_seconds));
                }
                Some(PollMedia::Photo(photo))
            }
            M::MessageMediaGeo(g) => Location::from_raw(&g.geo, None).map(PollMedia::Location),
            M::MessageMediaVenue(v) => Some(PollMedia::Venue(Venue::from_raw(v))),
            M::MessageMediaDocument(d) => {
                let Some(enums::Document::Document(doc)) = &d.document else {
                    return None;
                };
                Some(match DocumentMedia::from_raw(doc, None) {
                    DocumentMedia::Animation(a) => PollMedia::Animation(a),
                    DocumentMedia::Sticker(s) => PollMedia::Sticker(s),
                    DocumentMedia::Video(v) => PollMedia::Video(v),
                    // pyrofork parses a round video as a video here.
                    DocumentMedia::VideoNote(_) => PollMedia::Video(round_video(doc)),
                    DocumentMedia::Voice(v) => PollMedia::Voice(v),
                    DocumentMedia::Audio(a) => PollMedia::Audio(a),
                    DocumentMedia::Document(x) => PollMedia::Document(x),
                })
            }
            _ => None,
        }
    }
}

/// pyrofork `Video._parse` of a round video.
fn round_video(doc: &types::Document) -> Video {
    use enums::DocumentAttribute as D;
    let video = doc.attributes.iter().rev().find_map(|a| match a {
        D::DocumentAttributeVideo(v) => Some(v.as_ref()),
        _ => None,
    });
    let file_name = doc.attributes.iter().rev().find_map(|a| match a {
        D::DocumentAttributeFilename(f) => Some(f.file_name.clone()),
        _ => None,
    });
    Video {
        info: DocumentInfo::new(doc, FileType::Video, true),
        width: video.map_or(0, |v| v.w),
        height: video.map_or(0, |v| v.h),
        duration: video.map_or(0.0, |v| v.duration),
        file_name,
        supports_streaming: video.is_some_and(|v| v.supports_streaming),
        ttl_seconds: None,
    }
}

/// An answer option of a poll (pyrofork `PollOption`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PollOption {
    /// Its text.
    pub text: String,
    /// How many voted for it.
    pub voter_count: i32,
    /// Its bytes, which votes name.
    pub data: Option<Vec<u8>>,
    /// The entities of its text.
    pub entities: Vec<MessageEntity>,
    /// Its media.
    pub media: Option<PollMedia>,
    /// Who added it, in polls with open answers.
    pub author: Option<Chat>,
    /// When it was added (unix time).
    pub addition_date: Option<i32>,
}

impl PollOption {
    /// pyrofork `PollOption._parse`.
    pub fn from_raw(
        answer: &enums::PollAnswer,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
        voter_count: i32,
    ) -> PollOption {
        let a = match answer {
            enums::PollAnswer::PollAnswer(a) => a,
            // What the account sends; pyrofork fails on its missing option.
            enums::PollAnswer::InputPollAnswer(a) => {
                let enums::TextWithEntities::TextWithEntities(text) = &a.text;
                return PollOption {
                    text: text.text.clone(),
                    voter_count,
                    entities: entities(&text.entities),
                    ..PollOption::default()
                };
            }
        };
        let enums::TextWithEntities::TextWithEntities(text) = &a.text;
        PollOption {
            text: text.text.clone(),
            voter_count,
            data: Some(a.option.clone()),
            entities: entities(&text.entities),
            media: a.media.as_ref().and_then(PollMedia::from_raw),
            author: a.added_by.as_ref().and_then(|p| peer_chat(p, users, chats)),
            addition_date: time(a.date),
        }
    }
}

/// pyrofork `Chat._parse_peer`: the chat of a peer that came along.
fn peer_chat(
    peer: &enums::Peer,
    users: &HashMap<i64, enums::User>,
    chats: &HashMap<i64, enums::Chat>,
) -> Option<Chat> {
    match peer {
        enums::Peer::PeerUser(p) => users
            .get(&p.user_id)
            .and_then(User::from_raw)
            .map(|u| Chat::from_user(&u)),
        enums::Peer::PeerChat(p) => chats
            .get(&p.chat_id)
            .filter(|c| matches!(c, enums::Chat::Chat(_) | enums::Chat::ChatForbidden(_)))
            .and_then(Chat::from_raw),
        enums::Peer::PeerChannel(p) => chats
            .get(&p.channel_id)
            .filter(|c| {
                matches!(
                    c,
                    enums::Chat::Channel(_) | enums::Chat::ChannelForbidden(_)
                )
            })
            .and_then(Chat::from_raw),
    }
}

/// A poll (pyrofork `Poll`). The fields pyrofork leaves out of a poll known
/// only by its results (an update without the poll) are `None`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Poll {
    /// Its id.
    pub id: i64,
    /// Its question.
    pub question: String,
    /// Its options.
    pub options: Vec<PollOption>,
    /// The entities of its question.
    pub question_entities: Vec<MessageEntity>,
    /// How many voted.
    pub total_voter_count: Option<i32>,
    /// Closed.
    pub is_closed: bool,
    /// Voters are not shown.
    pub is_anonymous: Option<bool>,
    /// Regular or quiz.
    pub kind: Option<PollType>,
    /// More than one answer allowed.
    pub allows_multiple_answers: Option<bool>,
    /// The option the account chose.
    pub chosen_option_id: Option<i32>,
    /// The first correct option of a quiz.
    pub correct_option_id: Option<i32>,
    /// The explanation of a quiz.
    pub explanation: Option<String>,
    /// The entities of the explanation.
    pub explanation_entities: Option<Vec<MessageEntity>>,
    /// Seconds it stays open after being sent.
    pub open_period: Option<i32>,
    /// When it closes (unix time).
    pub close_date: Option<i32>,
    /// Users who voted lately.
    pub recent_voters: Option<Vec<User>>,
    /// Its media.
    pub media: Option<PollMedia>,
    /// The correct options of a quiz.
    pub correct_option_ids: Option<Vec<i32>>,
    /// The media of the explanation.
    pub explanation_media: Option<PollMedia>,
    /// Votes can be changed.
    pub allows_revoting: Option<bool>,
    /// Voters can add options.
    pub allows_adding_options: Option<bool>,
    /// Options are shown shuffled.
    pub shuffle_options: Option<bool>,
    /// Results are hidden until it closes.
    pub hide_results_until_closes: Option<bool>,
    /// Only members of the chat can vote.
    pub members_only: Option<bool>,
    /// The countries whose users can vote.
    pub country_codes: Option<Vec<String>>,
    /// The account made it.
    pub is_creator: Option<bool>,
    /// It has votes the account hasn't seen.
    pub has_unread_votes: Option<bool>,
    /// The account can see its statistics.
    pub can_view_statistics: Option<bool>,
}

/// The chosen and correct options of results, by option index.
fn chosen_and_correct<'a>(
    results: impl Iterator<Item = (usize, Option<&'a types::PollAnswerVoters>)>,
) -> (Option<i32>, Vec<i32>, Vec<i32>) {
    let mut chosen = None;
    let mut correct = Vec::new();
    let mut voters = Vec::new();
    for (i, result) in results {
        let i = i as i32;
        voters.push(result.and_then(|r| r.voters).unwrap_or(0));
        if let Some(r) = result {
            if r.chosen {
                chosen = Some(i);
            }
            if r.correct {
                correct.push(i);
            }
        }
    }
    (chosen, correct, voters)
}

/// pyrofork's recent voters: the users that came along (pyrofork keeps a
/// `None` for a missing user, D68), `None` for none.
fn recent_voters(
    peers: &Option<Vec<enums::Peer>>,
    users: &HashMap<i64, enums::User>,
) -> Option<Vec<User>> {
    let voters: Vec<User> = peers
        .iter()
        .flatten()
        .filter_map(|p| match p {
            enums::Peer::PeerUser(p) => users.get(&p.user_id).and_then(User::from_raw),
            _ => None,
        })
        .collect();
    Some(voters).filter(|v| !v.is_empty())
}

impl Poll {
    /// pyrofork `Poll._parse` of a poll and its results (`attached_media`
    /// from a message's media).
    pub fn from_raw(
        poll: &enums::Poll,
        results: &enums::PollResults,
        attached_media: Option<&enums::MessageMedia>,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> Poll {
        let enums::Poll::Poll(poll) = poll;
        let enums::PollResults::PollResults(results) = results;
        // pyrofork matches results by option bytes.
        let by_option: HashMap<&[u8], &types::PollAnswerVoters> = results
            .results
            .iter()
            .flatten()
            .map(|enums::PollAnswerVoters::PollAnswerVoters(r)| (r.option.as_slice(), r.as_ref()))
            .collect();
        let found: Vec<_> = poll
            .answers
            .iter()
            .map(|answer| match answer {
                enums::PollAnswer::PollAnswer(a) => by_option.get(a.option.as_slice()).copied(),
                enums::PollAnswer::InputPollAnswer(_) => None,
            })
            .collect();
        let (chosen, correct, voters) = chosen_and_correct(found.into_iter().enumerate());
        let options = poll
            .answers
            .iter()
            .zip(voters)
            .map(|(a, count)| PollOption::from_raw(a, users, chats, count))
            .collect();
        let enums::TextWithEntities::TextWithEntities(question) = &poll.question;
        Poll {
            id: poll.id,
            question: question.text.clone(),
            options,
            question_entities: entities(&question.entities),
            total_voter_count: results.total_voters,
            is_closed: poll.closed,
            is_anonymous: Some(!poll.public_voters),
            kind: Some(if poll.quiz {
                PollType::Quiz
            } else {
                PollType::Regular
            }),
            allows_multiple_answers: Some(poll.multiple_choice),
            chosen_option_id: chosen,
            correct_option_id: correct.first().copied(),
            explanation: results.solution.clone(),
            explanation_entities: results
                .solution_entities
                .as_ref()
                .filter(|e| !e.is_empty())
                .map(|e| entities(e)),
            open_period: poll.close_period,
            close_date: time(poll.close_date),
            recent_voters: recent_voters(&results.recent_voters, users),
            media: attached_media.and_then(PollMedia::from_raw),
            correct_option_ids: Some(correct).filter(|c| !c.is_empty()),
            explanation_media: results
                .solution_media
                .as_ref()
                .and_then(PollMedia::from_raw),
            allows_revoting: Some(!poll.revoting_disabled),
            allows_adding_options: Some(poll.open_answers),
            shuffle_options: Some(poll.shuffle_answers),
            hide_results_until_closes: Some(poll.hide_results_until_close),
            members_only: Some(poll.subscribers_only),
            country_codes: poll.countries_iso2.clone().filter(|c| !c.is_empty()),
            is_creator: Some(poll.creator),
            has_unread_votes: Some(results.has_unread_votes),
            can_view_statistics: Some(results.can_view_stats),
        }
    }

    /// pyrofork `Poll._parse_update`: the poll when the update has it
    /// (pyrofork passes no chats: option authors are users only), else its
    /// results with options of their bytes and votes.
    pub fn from_update(u: &types::UpdateMessagePoll, users: &HashMap<i64, enums::User>) -> Poll {
        if let Some(poll) = &u.poll {
            return Poll::from_raw(poll, &u.results, None, users, &HashMap::new());
        }
        let enums::PollResults::PollResults(results) = &u.results;
        let raw: Vec<&types::PollAnswerVoters> = results
            .results
            .iter()
            .flatten()
            .map(|enums::PollAnswerVoters::PollAnswerVoters(r)| r.as_ref())
            .collect();
        let (chosen, correct, voters) =
            chosen_and_correct(raw.iter().map(|r| Some(*r)).enumerate());
        let options = raw
            .iter()
            .zip(voters)
            .map(|(r, voter_count)| PollOption {
                voter_count,
                data: Some(r.option.clone()),
                ..PollOption::default()
            })
            .collect();
        Poll {
            id: u.poll_id,
            options,
            total_voter_count: results.total_voters,
            chosen_option_id: chosen,
            correct_option_id: correct.first().copied(),
            correct_option_ids: Some(correct).filter(|c| !c.is_empty()),
            recent_voters: recent_voters(&results.recent_voters, users),
            ..Poll::default()
        }
    }
}

/// An option of a poll to send or to add (pyrofork's `PollOption` as
/// send_poll and add_poll_option take it, D69).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InputPollOption {
    /// Its text.
    pub text: String,
    /// Parse mode of the text (the client's when `None`).
    pub parse_mode: Option<crate::parser::ParseMode>,
    /// Entities of the text instead of parsing.
    pub entities: Option<Vec<MessageEntity>>,
    /// Its media.
    pub media: Option<crate::types::InputMedia>,
}

impl InputPollOption {
    /// An option with this text.
    pub fn new(text: impl Into<String>) -> InputPollOption {
        InputPollOption {
            text: text.into(),
            ..InputPollOption::default()
        }
    }
}

impl From<&str> for InputPollOption {
    fn from(text: &str) -> Self {
        InputPollOption::new(text)
    }
}

impl From<String> for InputPollOption {
    fn from(text: String) -> Self {
        InputPollOption::new(text)
    }
}

/// A statistics graph (pyrofork `StatisticalGraphData`,
/// `StatisticalGraphAsync` and `StatisticalGraphError`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatisticalGraph {
    /// The graph's data.
    Data {
        /// The graph as JSON.
        json_data: String,
        /// The token to zoom in.
        zoom_token: Option<String>,
    },
    /// A graph to load with this token.
    Async {
        /// The token.
        token: String,
    },
    /// The graph could not be made.
    Error {
        /// Why.
        error_message: String,
    },
}

impl StatisticalGraph {
    /// pyrofork `StatisticalGraph._parse`.
    pub fn from_raw(graph: &enums::StatsGraph) -> StatisticalGraph {
        match graph {
            enums::StatsGraph::StatsGraph(g) => {
                let enums::DataJSON::DataJSON(json) = &g.json;
                StatisticalGraph::Data {
                    json_data: json.data.clone(),
                    zoom_token: g.zoom_token.clone(),
                }
            }
            enums::StatsGraph::StatsGraphAsync(g) => StatisticalGraph::Async {
                token: g.token.clone(),
            },
            enums::StatsGraph::StatsGraphError(g) => StatisticalGraph::Error {
                error_message: g.error.clone(),
            },
        }
    }
}

/// The votes of a poll (pyrofork `PollVoteStatistics`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PollVoteStatistics {
    /// How the votes are spread.
    pub vote_graph: StatisticalGraph,
}
