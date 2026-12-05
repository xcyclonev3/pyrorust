//! A business account's information (pyrofork `BusinessInfo`,
//! `BusinessMessage`, `BusinessRecipients`, `BusinessWorkingHours`,
//! `BusinessWeeklyOpen` and `enums.BusinessSchedule`, D168).

use std::collections::HashMap;

use pyrorust_tl::enums;

use crate::types::{Location, User};

/// When an away message is sent (pyrofork `enums.BusinessSchedule`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BusinessSchedule {
    /// Always.
    Always,
    /// Outside of the working hours.
    OutsideWorkHours,
    /// Between `start_date` and `end_date`.
    Custom,
}

/// Who a business message is sent to (pyrofork `BusinessRecipients`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BusinessRecipients {
    /// The chats there are already.
    pub existing_chats: bool,
    /// New chats.
    pub new_chats: bool,
    /// The contacts.
    pub contacts: bool,
    /// The users who aren't contacts.
    pub non_contacts: bool,
    /// Everyone but the chosen ones.
    pub exclude_selected: bool,
    /// The users chosen (a user with only its id when it didn't come
    /// along; pyrofork: `None` for none).
    pub users: Vec<User>,
}

impl BusinessRecipients {
    /// pyrofork `BusinessRecipients._parse`.
    pub fn from_raw(
        recipients: &enums::BusinessRecipients,
        users: &HashMap<i64, enums::User>,
    ) -> BusinessRecipients {
        let enums::BusinessRecipients::BusinessRecipients(r) = recipients;
        BusinessRecipients {
            existing_chats: r.existing_chats,
            new_chats: r.new_chats,
            contacts: r.contacts,
            non_contacts: r.non_contacts,
            exclude_selected: r.exclude_selected,
            // pyrofork `User._parse_id`: a deleted user is left out.
            users: r
                .users
                .iter()
                .flatten()
                .filter_map(|id| match users.get(id) {
                    Some(user) => User::from_raw(user),
                    None => Some(User {
                        id: *id,
                        ..User::default()
                    }),
                })
                .collect(),
        }
    }
}

/// A greeting or away message of a business account (pyrofork
/// `BusinessMessage`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusinessMessage {
    /// The quick reply shortcut sent.
    pub shortcut_id: i32,
    /// A greeting message.
    pub is_greeting: bool,
    /// An away message.
    pub is_away: bool,
    /// For a greeting: the days without messages after which it is sent.
    pub no_activity_days: Option<i32>,
    /// For an away message: only sent while the account is offline.
    pub offline_only: bool,
    /// Who it is sent to.
    pub recipients: BusinessRecipients,
    /// For an away message: when it is sent.
    pub schedule: Option<BusinessSchedule>,
    /// For a custom schedule: when it starts (unix time).
    pub start_date: Option<i32>,
    /// For a custom schedule: when it ends (unix time).
    pub end_date: Option<i32>,
}

impl BusinessMessage {
    /// pyrofork `BusinessMessage._parse` of a greeting message.
    pub fn from_greeting(
        message: &enums::BusinessGreetingMessage,
        users: &HashMap<i64, enums::User>,
    ) -> BusinessMessage {
        let enums::BusinessGreetingMessage::BusinessGreetingMessage(m) = message;
        BusinessMessage {
            shortcut_id: m.shortcut_id,
            is_greeting: true,
            is_away: false,
            no_activity_days: Some(m.no_activity_days),
            offline_only: false,
            recipients: BusinessRecipients::from_raw(&m.recipients, users),
            schedule: None,
            start_date: None,
            end_date: None,
        }
    }

    /// pyrofork `BusinessMessage._parse` of an away message.
    pub fn from_away(
        message: &enums::BusinessAwayMessage,
        users: &HashMap<i64, enums::User>,
    ) -> BusinessMessage {
        use enums::BusinessAwayMessageSchedule as S;
        let enums::BusinessAwayMessage::BusinessAwayMessage(m) = message;
        let (schedule, start_date, end_date) = match &m.schedule {
            S::BusinessAwayMessageScheduleAlways => (BusinessSchedule::Always, None, None),
            S::BusinessAwayMessageScheduleOutsideWorkHours => {
                (BusinessSchedule::OutsideWorkHours, None, None)
            }
            S::BusinessAwayMessageScheduleCustom(c) => (
                BusinessSchedule::Custom,
                Some(c.start_date),
                Some(c.end_date),
            ),
        };
        BusinessMessage {
            shortcut_id: m.shortcut_id,
            is_greeting: false,
            is_away: true,
            no_activity_days: None,
            offline_only: m.offline_only,
            recipients: BusinessRecipients::from_raw(&m.recipients, users),
            schedule: Some(schedule),
            start_date,
            end_date,
        }
    }
}

/// An opening range of a week, in minutes from Monday 00:00 (pyrofork
/// `BusinessWeeklyOpen`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BusinessWeeklyOpen {
    /// When it opens.
    pub start_minute: i32,
    /// When it closes.
    pub end_minute: i32,
}

/// The working hours of a business account (pyrofork
/// `BusinessWorkingHours`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusinessWorkingHours {
    /// The time zone.
    pub timezone: String,
    /// The opening ranges of the week.
    pub working_hours: Vec<BusinessWeeklyOpen>,
    /// It is open now.
    pub is_open_now: bool,
}

impl BusinessWorkingHours {
    /// pyrofork `BusinessWorkingHours._parse`.
    pub fn from_raw(hours: &enums::BusinessWorkHours) -> BusinessWorkingHours {
        let enums::BusinessWorkHours::BusinessWorkHours(h) = hours;
        BusinessWorkingHours {
            timezone: h.timezone_id.clone(),
            working_hours: h
                .weekly_open
                .iter()
                .map(
                    |enums::BusinessWeeklyOpen::BusinessWeeklyOpen(o)| BusinessWeeklyOpen {
                        start_minute: o.start_minute,
                        end_minute: o.end_minute,
                    },
                )
                .collect(),
            is_open_now: h.open_now,
        }
    }
}

/// A business account's information (pyrofork `BusinessInfo`).
#[derive(Debug, Clone, PartialEq)]
pub struct BusinessInfo {
    /// Its address, when it has a location.
    pub address: Option<String>,
    /// Its location on the map.
    pub location: Option<Location>,
    /// Its greeting message.
    pub greeting_message: Option<BusinessMessage>,
    /// Its away message.
    pub away_message: Option<BusinessMessage>,
    /// Its working hours.
    pub working_hours: Option<BusinessWorkingHours>,
}

impl BusinessInfo {
    /// pyrofork `BusinessInfo._parse` of a full user: none without any of
    /// it.
    pub fn from_user_full(
        full: &pyrorust_tl::types::UserFull,
        users: &HashMap<i64, enums::User>,
    ) -> Option<BusinessInfo> {
        if full.business_work_hours.is_none()
            && full.business_location.is_none()
            && full.business_greeting_message.is_none()
            && full.business_away_message.is_none()
        {
            return None;
        }
        let location = full
            .business_location
            .as_ref()
            .map(|enums::BusinessLocation::BusinessLocation(l)| l);
        Some(BusinessInfo {
            address: location.map(|l| l.address.clone()),
            location: location
                .and_then(|l| l.geo_point.as_ref())
                .and_then(|g| Location::from_raw(g, None)),
            greeting_message: full
                .business_greeting_message
                .as_ref()
                .map(|m| BusinessMessage::from_greeting(m, users)),
            away_message: full
                .business_away_message
                .as_ref()
                .map(|m| BusinessMessage::from_away(m, users)),
            working_hours: full
                .business_work_hours
                .as_ref()
                .map(BusinessWorkingHours::from_raw),
        })
    }
}
