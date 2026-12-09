use crate::{Error, ModelIdentity, Result};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt::Write as _};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Provenance {
    #[serde(rename = "engineID")]
    pub engine_id: String,
    #[serde(rename = "modelID")]
    pub model_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_identity: Option<ModelIdentity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime_revisions: Option<BTreeMap<String, String>>,
    #[serde(
        rename = "runtimeBuildSHA256",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub runtime_build_sha256: Option<String>,
}
impl Provenance {
    /// Legacy or unpinned providers keep their identity unknown rather than
    /// inferring a current catalog revision for historical transcripts.
    pub fn new(engine_id: impl Into<String>, model_id: impl Into<String>) -> Self {
        Self {
            engine_id: engine_id.into(),
            model_id: model_id.into(),
            model_identity: None,
            runtime_revisions: None,
            runtime_build_sha256: None,
        }
    }
    pub fn validate(&self) -> Result<()> {
        if self.engine_id.trim().is_empty()
            || self.model_id.trim().is_empty()
            || self.engine_id.bytes().any(|v| v.is_ascii_control())
            || self.model_id.bytes().any(|v| v.is_ascii_control())
        {
            return Err(Error::InvalidInput(
                "transcript provenance is required".into(),
            ));
        }
        if let Some(identity) = &self.model_identity {
            identity.validate()?;
        }
        if let Some(revisions) = &self.runtime_revisions {
            if revisions.is_empty()
                || revisions.iter().any(|(runtime, revision)| {
                    !crate::model::identity_component(runtime)
                        || !crate::model::pinned_hex(revision, 40)
                })
            {
                return Err(Error::InvalidInput(
                    "invalid pinned runtime revisions".into(),
                ));
            }
        }
        if self
            .runtime_build_sha256
            .as_ref()
            .is_some_and(|v| !crate::model::pinned_hex(v, 64))
        {
            return Err(Error::InvalidInput(
                "invalid pinned runtime build SHA-256".into(),
            ));
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TimingMethod {
    Recognizer,
    ForcedAlignment,
    Manual,
    Estimated,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Word {
    pub text: String,
    pub start_seconds: Option<f64>,
    pub end_seconds: Option<f64>,
    pub confidence: Option<f64>,
    pub timing_method: Option<TimingMethod>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Segment {
    pub text: String,
    #[serde(default)]
    pub words: Vec<Word>,
    pub start_seconds: Option<f64>,
    pub end_seconds: Option<f64>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Transcript {
    pub segments: Vec<Segment>,
    pub language: Option<String>,
    pub provenance: Provenance,
    pub alignment_provenance: Option<Provenance>,
}
fn times(start: Option<f64>, end: Option<f64>) -> Result<()> {
    match (start, end) {
        (None, None) => Ok(()),
        (Some(a), Some(b)) if a.is_finite() && b.is_finite() && a >= 0. && b >= a => Ok(()),
        _ => Err(Error::InvalidInput(
            "times must be paired, finite, nonnegative and ordered".into(),
        )),
    }
}
impl Transcript {
    /// Validate after deserialization and before every operation. Public mutable
    /// records are deliberately plain data; invalid data never reaches inference/export.
    pub fn validate(&self) -> Result<()> {
        self.provenance.validate()?;
        if let Some(provenance) = &self.alignment_provenance {
            provenance.validate()?;
        }
        let mut previous_start = 0.;
        for segment in &self.segments {
            times(segment.start_seconds, segment.end_seconds)?;
            for word in &segment.words {
                times(word.start_seconds, word.end_seconds)?;
                if let Some(c) = word.confidence {
                    if !c.is_finite() || !(0. ..=1.).contains(&c) {
                        return Err(Error::InvalidInput(
                            "confidence must be between zero and one".into(),
                        ));
                    }
                }
                if word.start_seconds.is_none() && word.timing_method.is_some() {
                    return Err(Error::InvalidInput(
                        "untimed words cannot declare timing provenance".into(),
                    ));
                }
                if let Some(start) = word.start_seconds {
                    if start < previous_start {
                        return Err(Error::InvalidInput(
                            "word times must be ordered on the source clock".into(),
                        ));
                    }
                    previous_start = start;
                }
            }
        }
        Ok(())
    }
    pub fn from_json(bytes: &[u8]) -> Result<Self> {
        let transcript: Self =
            serde_json::from_slice(bytes).map_err(|v| Error::InvalidInput(v.to_string()))?;
        transcript.validate()?;
        Ok(transcript)
    }
    pub fn has_complete_word_timing(&self) -> bool {
        self.segments.iter().all(|segment| {
            let mut has_visible_words = false;
            for word in &segment.words {
                if word.text.trim().is_empty() {
                    continue;
                }
                if word.start_seconds.is_none() || word.end_seconds.is_none() {
                    return false;
                }
                has_visible_words = true;
            }
            has_visible_words || segment.text.trim().is_empty()
        })
    }
    /// Atomic batch correction: all indices are checked before any change. Only
    /// edited segments lose their words; the transcript-level alignment claim is cleared.
    pub fn correcting(&self, changes: &[(usize, String)]) -> Result<Self> {
        self.validate()?;
        let mut indices = std::collections::HashSet::new();
        for (index, _) in changes {
            if *index >= self.segments.len() || !indices.insert(*index) {
                return Err(Error::InvalidInput(
                    "invalid or repeated correction index".into(),
                ));
            }
        }
        let mut result = self.clone();
        for (index, text) in changes {
            result.segments[*index].text.clone_from(text);
            result.segments[*index].words.clear();
        }
        if !changes.is_empty() {
            result.alignment_provenance = None;
        }
        Ok(result)
    }
    pub fn offsetting(&self, offset: f64) -> Result<Self> {
        if !offset.is_finite() {
            return Err(Error::InvalidInput("source offset must be finite".into()));
        }
        self.validate()?;
        let mut result = self.clone();
        for segment in &mut result.segments {
            segment.start_seconds = segment.start_seconds.map(|v| v + offset);
            segment.end_seconds = segment.end_seconds.map(|v| v + offset);
            for word in &mut segment.words {
                word.start_seconds = word.start_seconds.map(|v| v + offset);
                word.end_seconds = word.end_seconds.map(|v| v + offset);
            }
        }
        result.validate()?;
        Ok(result)
    }
}
#[derive(Debug, Clone)]
pub struct CaptionOptions {
    pub maximum_characters: usize,
    pub maximum_words: usize,
    pub maximum_duration: f64,
    pub maximum_pause: f64,
}
impl Default for CaptionOptions {
    fn default() -> Self {
        Self {
            maximum_characters: 42,
            maximum_words: 6,
            maximum_duration: 3.,
            maximum_pause: 0.6,
        }
    }
}
#[derive(Debug, Clone, Default)]
pub struct CaptionWindow {
    pub source_start: f64,
    pub source_end: Option<f64>,
    pub timeline_start: f64,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CaptionCue {
    pub start_seconds: f64,
    pub end_seconds: f64,
    pub text: String,
    pub words: Vec<Word>,
}
#[derive(Default)]
struct CaptionText {
    text: String,
    characters: usize,
    trailing_whitespace: usize,
}
impl CaptionText {
    fn separator(&self, text: &str, unspaced: bool) -> bool {
        let cjk = |c: char| matches!(c as u32, 0x3040..=0x30ff|0x3400..=0x9fff|0xf900..=0xfaff|0x20000..=0x3134f);
        !self.text.is_empty()
            && !unspaced
            && !text.chars().next().is_some_and(|v| {
                v.is_whitespace() || ".,!?;:%…)]}’”。，、！？；：％）》」』】".contains(v) || cjk(v)
            })
            && !self
                .text
                .chars()
                .next_back()
                .is_some_and(|v| v.is_whitespace() || "([{‘“（《「『【".contains(v) || cjk(v))
    }
    fn projected_count(&self, visible_characters: usize, separator: bool) -> usize {
        self.characters + self.trailing_whitespace + usize::from(separator) + visible_characters
    }
    fn push(&mut self, text: &str, visible_characters: usize, separator: bool) {
        if separator {
            self.text.push(' ');
        }
        self.text.push_str(text);
        self.characters = self.projected_count(visible_characters, separator);
        self.trailing_whitespace = text.chars().rev().take_while(|v| v.is_whitespace()).count();
    }
    fn finish(&mut self) -> String {
        let mut value = std::mem::take(self);
        value.text.truncate(value.text.trim_end().len());
        value.text
    }
}
pub fn caption_cues(
    transcript: &Transcript,
    options: &CaptionOptions,
    window: &CaptionWindow,
) -> Result<Vec<CaptionCue>> {
    transcript.validate()?;
    if !transcript.has_complete_word_timing() {
        return Err(Error::MissingWordTiming);
    }
    if options.maximum_characters == 0
        || options.maximum_words == 0
        || !options.maximum_duration.is_finite()
        || options.maximum_duration <= 0.
        || !options.maximum_pause.is_finite()
        || options.maximum_pause < 0.
        || !window.timeline_start.is_finite()
        || window.timeline_start < 0.
    {
        return Err(Error::InvalidInput("invalid caption limits/window".into()));
    }
    times(
        Some(window.source_start),
        Some(window.source_end.unwrap_or(window.source_start)),
    )?;
    let mut cues = Vec::new();
    let mut group = Vec::<Word>::new();
    let mut text = CaptionText::default();
    let unspaced = transcript
        .language
        .as_deref()
        .and_then(|locale| locale.split(['-', '_', '@']).next())
        .is_some_and(|language| {
            ["zh", "ja", "th", "lo", "km", "my"]
                .iter()
                .any(|code| language.eq_ignore_ascii_case(code))
        });
    let flush = |group: &mut Vec<Word>, text: &mut CaptionText, cues: &mut Vec<CaptionCue>| {
        let cue_text = text.finish();
        if let Some(start) = group.first().and_then(|v| v.start_seconds) {
            let end = group
                .iter()
                .filter_map(|v| v.end_seconds)
                .fold(start, f64::max);
            if end > start {
                cues.push(CaptionCue {
                    start_seconds: start,
                    end_seconds: end,
                    text: cue_text,
                    words: std::mem::take(group),
                });
            }
        }
        group.clear();
    };
    for word in transcript.segments.iter().flat_map(|v| &v.words) {
        // Empty segments may contain untimed whitespace. These tokens do not
        // appear in captions and should not require timing.
        if word.text.trim().is_empty() {
            continue;
        }
        let (Some(start), Some(end)) = (word.start_seconds, word.end_seconds) else {
            return Err(Error::MissingWordTiming);
        };
        let trim_end = window.source_end.unwrap_or(f64::INFINITY);
        if end < window.source_start
            || start >= trim_end
            || (end == window.source_start && start < end)
        {
            continue;
        }
        let start = start.max(window.source_start) - window.source_start + window.timeline_start;
        let end = end.min(trim_end) - window.source_start + window.timeline_start;
        times(Some(start), Some(end))?;
        let mut word = word.clone();
        word.start_seconds = Some(start);
        word.end_seconds = Some(end);
        let mut text_part = if group.is_empty() {
            word.text.trim_start()
        } else {
            &word.text
        };
        let mut visible_characters = text_part.trim_end().chars().count();
        let mut separator = text.separator(text_part, unspaced);
        if let (Some(first), Some(last)) = (group.first(), group.last()) {
            if group.len() >= options.maximum_words
                || end - first.start_seconds.unwrap() > options.maximum_duration
                || start - last.end_seconds.unwrap() > options.maximum_pause
                || text.projected_count(visible_characters, separator) > options.maximum_characters
            {
                flush(&mut group, &mut text, &mut cues);
                text_part = word.text.trim_start();
                visible_characters = text_part.trim_end().chars().count();
                separator = false;
            }
        }
        let sentence = word
            .text
            .trim()
            .ends_with(['.', '!', '?', '。', '！', '？', '…']);
        text.push(text_part, visible_characters, separator);
        group.push(word);
        if sentence {
            flush(&mut group, &mut text, &mut cues);
        }
    }
    flush(&mut group, &mut text, &mut cues);
    Ok(cues)
}
pub fn export_captions(cues: &[CaptionCue], web_vtt: bool) -> Result<String> {
    fn timestamp_ms(value: f64) -> Result<u64> {
        if !value.is_finite() || !(0. ..=9_000_000_000_000.).contains(&value) {
            return Err(Error::InvalidInput(
                "caption timestamp exceeds export limits".into(),
            ));
        }
        Ok((value * 1000.).round() as u64)
    }
    fn write_timestamp(result: &mut String, ms: u64, separator: char) {
        write!(
            result,
            "{:02}:{:02}:{:02}{separator}{:03}",
            ms / 3_600_000,
            ms / 60_000 % 60,
            ms / 1000 % 60,
            ms % 1000
        )
        .expect("writing to String cannot fail");
    }
    let mut result = if web_vtt {
        "WEBVTT\n\n".into()
    } else {
        String::new()
    };
    let mut previous = 0.;
    for (index, cue) in cues.iter().enumerate() {
        times(Some(cue.start_seconds), Some(cue.end_seconds))?;
        if cue.end_seconds <= cue.start_seconds || cue.start_seconds < previous {
            return Err(Error::InvalidInput(
                "caption cues must have ordered positive durations".into(),
            ));
        }
        previous = cue.start_seconds;
        if !web_vtt {
            writeln!(result, "{}", index + 1).expect("writing to String cannot fail");
        }
        let separator = if web_vtt { '.' } else { ',' };
        let end = cue
            .end_seconds
            .max(((cue.start_seconds * 1000.).round() + 1.) / 1000.);
        write_timestamp(&mut result, timestamp_ms(cue.start_seconds)?, separator);
        result.push_str(" --> ");
        write_timestamp(&mut result, timestamp_ms(end)?, separator);
        result.push('\n');
        for (line_index, line) in cue.text.lines().enumerate() {
            if line_index != 0 {
                result.push(' ');
            }
            let mut unescaped = 0;
            // Rust lines handles LF and CRLF. Subtitle parsers can also
            // treat a bare carriage return as a structural line break.
            for (index, value) in line.match_indices(['&', '<', '>', '\r']) {
                result.push_str(&line[unescaped..index]);
                result.push_str(match value {
                    "&" => "&amp;",
                    "<" => "&lt;",
                    ">" => "&gt;",
                    _ => " ",
                });
                unescaped = index + value.len();
            }
            result.push_str(&line[unescaped..]);
        }
        result.push_str("\n\n");
    }
    Ok(result)
}
