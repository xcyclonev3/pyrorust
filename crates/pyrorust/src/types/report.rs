//! Results of reports (pyrofork `types/messages_and_media/report_result.py`,
//! `report_option.py` and `enums/report_result_type.py`).

use pyrorust_tl::enums;

/// What a report needs next (pyrofork `enums.ReportResultType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportResultType {
    /// The report was sent.
    Reported,
    /// An option must be chosen: report again with one of `options`.
    OptionRequired,
    /// A text must be written: report again with `option_id` and the text.
    TextRequired,
}

/// An option of a report (pyrofork `ReportOption`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportOption {
    /// What to report again with.
    pub id: Vec<u8>,
    /// What it says.
    pub text: String,
}

/// The result of a report (pyrofork `ReportResult`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportResult {
    /// What the report needs next.
    pub kind: ReportResultType,
    /// The title of the options, when one must be chosen.
    pub title: Option<String>,
    /// The options to choose from.
    pub options: Vec<ReportOption>,
    /// The option to report again with, when a text must be written.
    pub option_id: Option<Vec<u8>>,
    /// The text may be left empty.
    pub is_text_optional: bool,
}

impl ReportResult {
    /// pyrofork `ReportResult._parse`.
    pub fn from_raw(result: &enums::ReportResult) -> Self {
        let reported = ReportResult {
            kind: ReportResultType::Reported,
            title: None,
            options: Vec::new(),
            option_id: None,
            is_text_optional: false,
        };
        match result {
            enums::ReportResult::ReportResultChooseOption(r) => ReportResult {
                kind: ReportResultType::OptionRequired,
                title: Some(r.title.clone()),
                options: r
                    .options
                    .iter()
                    .map(|o| {
                        let enums::MessageReportOption::MessageReportOption(o) = o;
                        ReportOption {
                            id: o.option.clone(),
                            text: o.text.clone(),
                        }
                    })
                    .collect(),
                ..reported
            },
            enums::ReportResult::ReportResultAddComment(r) => ReportResult {
                kind: ReportResultType::TextRequired,
                option_id: Some(r.option.clone()),
                is_text_optional: r.optional,
                ..reported
            },
            enums::ReportResult::ReportResultReported => reported,
        }
    }
}
