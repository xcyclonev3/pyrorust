//! The platform a client says it runs on (pyrofork `enums.ClientPlatform`,
//! D174).

/// Valid platforms for a [`crate::Client`] (pyrofork
/// `enums.ClientPlatform`; the default is `Other`, as pyrofork's Client).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ClientPlatform {
    /// Android.
    Android,
    /// iOS.
    Ios,
    /// Windows Phone.
    Wp,
    /// Blackberry.
    Bb,
    /// Desktop.
    Desktop,
    /// Web.
    Web,
    /// Ubuntu Phone.
    Ubp,
    /// Other.
    #[default]
    Other,
}

impl ClientPlatform {
    /// pyrofork's value (`AutoName`: the lowercase name), as Telegram takes
    /// it.
    pub fn value(self) -> &'static str {
        match self {
            ClientPlatform::Android => "android",
            ClientPlatform::Ios => "ios",
            ClientPlatform::Wp => "wp",
            ClientPlatform::Bb => "bb",
            ClientPlatform::Desktop => "desktop",
            ClientPlatform::Web => "web",
            ClientPlatform::Ubp => "ubp",
            ClientPlatform::Other => "other",
        }
    }
}
