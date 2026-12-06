//! Games.

use std::collections::HashMap;

use pyrorust_tl::{enums, types};

use crate::types::{Animation, Photo, User};

/// A game.
#[derive(Debug, Clone, PartialEq)]
pub struct Game {
    /// Its id.
    pub id: i64,
    /// Its title.
    pub title: String,
    /// Its short name.
    pub short_name: String,
    /// Its description.
    pub description: String,
    /// Its photo.
    pub photo: Option<Photo>,
    /// Its animation.
    pub animation: Option<Animation>,
}

impl Game {
    /// Parses a raw `MessageMediaGame`.
    pub fn from_raw(media: &types::MessageMediaGame) -> Self {
        let enums::Game::Game(g) = &media.game;
        let animation = match &g.document {
            Some(enums::Document::Document(doc)) => {
                // The last attribute of each kind.
                let mut video = None;
                let mut file_name = None;
                for attribute in &doc.attributes {
                    match attribute {
                        enums::DocumentAttribute::DocumentAttributeVideo(v) => video = Some(&**v),
                        enums::DocumentAttribute::DocumentAttributeFilename(f) => {
                            file_name = Some(f.file_name.clone());
                        }
                        _ => {}
                    }
                }
                Some(Animation::from_document(doc, video, file_name))
            }
            _ => None,
        };
        Game {
            id: g.id,
            title: g.title.clone(),
            short_name: g.short_name.clone(),
            description: g.description.clone(),
            photo: Photo::from_raw(&g.photo, None),
            animation,
        }
    }
}

/// A score of a game's high score table.
#[derive(Debug, Clone, PartialEq)]
pub struct GameHighScore {
    /// The player (a user with only its id when it didn't come along).
    pub user: Option<User>,
    /// The score.
    pub score: i32,
    /// The position in the table.
    pub position: Option<i32>,
}

impl GameHighScore {
    /// Parses a raw `HighScore`.
    pub fn from_raw(score: &enums::HighScore, users: &HashMap<i64, enums::User>) -> Self {
        let enums::HighScore::HighScore(s) = score;
        let user = match users.get(&s.user_id) {
            None => Some(User {
                id: s.user_id,
                ..User::default()
            }),
            Some(u) => User::from_raw(u),
        };
        GameHighScore {
            user,
            score: s.score,
            position: Some(s.pos),
        }
    }
}
