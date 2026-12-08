use crate::domain::*;
use anyhow::{bail, ensure, Context, Result};
use std::path::Path;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

#[derive(Debug, Clone, PartialEq)]
pub struct Subtitle {
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
    pub speaker: Option<String>,
    pub color: Option<String>,
}

/// Clamp decoder segment timestamps to measured speech, leaving silence empty.
pub fn bound_to_speech(cue: &mut Cue, start: i64, end: i64) -> bool {
    cue.start_ms = cue.start_ms.max(start);
    cue.end_ms = cue.end_ms.min(end);
    cue.end_ms > cue.start_ms && !cue.source_text.trim().is_empty()
}

/// One VAD speech interval placed inside a packed Whisper audio buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackedSpan {
    pub orig_start_ms: i64,
    pub orig_end_ms: i64,
    pub clip_start_ms: i64,
    pub clip_end_ms: i64,
    pub packed_start_ms: i64,
    pub packed_end_ms: i64,
}

/// Token timestamp + probability emitted by Whisper inside a packed batch.
#[derive(Debug, Clone)]
pub struct PackedToken {
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
    pub probability: f32,
}

/// Threshold below which a cue is highlighted as low confidence for review.
pub const LOW_CONFIDENCE_THRESHOLD: f32 = 0.65;

/// Pack VAD speech spans into compact batches (<= `max_batch_ms`, e.g. 29_500 ms)
/// separated by `separator_ms` of silence so Whisper runs one 30-second encoder
/// pass per packed batch instead of once per short utterance.
pub fn pack_speech_spans(
    speech: &[(i64, i64)],
    audio_duration_ms: i64,
    pad_ms: i64,
    separator_ms: i64,
    max_batch_ms: i64,
) -> Vec<Vec<PackedSpan>> {
    let max_batch_ms = max_batch_ms.max(1000);
    let pad_ms = pad_ms.max(0);
    let separator_ms = separator_ms.max(0);
    // Normalize, split any single continuous speech span longer than max_batch_ms,
    // and ensure padded clips do not overlap each other.
    let mut pieces: Vec<(i64, i64, i64, i64)> = Vec::new();
    let mut prev_clip_end = 0i64;
    for &(raw_start, raw_end) in speech {
        let orig_start = raw_start.clamp(0, audio_duration_ms);
        let orig_end = raw_end.clamp(0, audio_duration_ms);
        if orig_end <= orig_start {
            continue;
        }
        let mut s = orig_start;
        while s < orig_end {
            let chunk_budget = (max_batch_ms - pad_ms * 2).max(1000);
            let e = (s + chunk_budget).min(orig_end);
            let clip_start = (s - pad_ms).max(prev_clip_end).min(s);
            let clip_end = (e + pad_ms).min(audio_duration_ms).max(e);
            if clip_end > clip_start {
                pieces.push((s, e, clip_start, clip_end));
                prev_clip_end = clip_end;
            }
            s = e;
        }
    }
    let mut batches: Vec<Vec<PackedSpan>> = Vec::new();
    let mut current: Vec<PackedSpan> = Vec::new();
    let mut cursor = 0i64;
    for (orig_start, orig_end, clip_start, clip_end) in pieces {
        let clip_len = clip_end - clip_start;
        let needed = if current.is_empty() {
            clip_len
        } else {
            separator_ms + clip_len
        };
        if !current.is_empty() && cursor + needed > max_batch_ms {
            batches.push(std::mem::take(&mut current));
            cursor = 0;
        }
        if !current.is_empty() {
            cursor += separator_ms;
        }
        current.push(PackedSpan {
            orig_start_ms: orig_start,
            orig_end_ms: orig_end,
            clip_start_ms: clip_start,
            clip_end_ms: clip_end,
            packed_start_ms: cursor,
            packed_end_ms: cursor + clip_len,
        });
        cursor += clip_len;
    }
    if !current.is_empty() {
        batches.push(current);
    }
    batches
}

fn map_packed_time(span: &PackedSpan, packed_ms: i64) -> i64 {
    let offset = (packed_ms - span.packed_start_ms).clamp(0, span.clip_end_ms - span.clip_start_ms);
    span.clip_start_ms + offset
}

fn word_confidence(subword_probs: &[f32]) -> f32 {
    if subword_probs.len() == 1 {
        return subword_probs[0];
    }
    if subword_probs.contains(&0.0) {
        return 0.0;
    }
    let log_sum: f32 = subword_probs.iter().map(|p| p.max(1e-6).ln()).sum();
    (log_sum / subword_probs.len() as f32).exp().clamp(0.0, 1.0)
}

fn analyze_confidence(tokens: &[PackedToken], no_speech_prob: f32) -> (Option<f32>, Vec<String>) {
    let mut word_scores: Vec<f32> = Vec::new();
    let mut low_words: Vec<String> = Vec::new();
    let mut current_word_probs: Vec<f32> = Vec::new();
    let mut current_word_text = String::new();
    let mut fallback_probs: Vec<f32> = Vec::new();

    let flush_word =
        |probs: &mut Vec<f32>, text: &mut String, scores: &mut Vec<f32>, low: &mut Vec<String>| {
            if probs.is_empty() {
                text.clear();
                return;
            }
            let score = word_confidence(probs);
            scores.push(score);
            if score < LOW_CONFIDENCE_THRESHOLD {
                let clean = text
                    .trim()
                    .trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’')
                    .to_string();
                if !clean.is_empty() && !low.contains(&clean) {
                    low.push(clean);
                }
            }
            probs.clear();
            text.clear();
        };

    for tok in tokens {
        if !tok.probability.is_finite() || tok.probability < 0.0 {
            continue;
        }
        let prob = tok.probability.clamp(0.0, 1.0);
        fallback_probs.push(prob);

        let starts_space = tok.text.chars().next().is_some_and(char::is_whitespace);
        let has_alnum = tok.text.chars().any(char::is_alphanumeric);

        if starts_space || !has_alnum {
            flush_word(
                &mut current_word_probs,
                &mut current_word_text,
                &mut word_scores,
                &mut low_words,
            );
        }
        if has_alnum {
            current_word_probs.push(prob);
            current_word_text.push_str(tok.text.trim_start());
        }
    }
    flush_word(
        &mut current_word_probs,
        &mut current_word_text,
        &mut word_scores,
        &mut low_words,
    );

    let base = if !word_scores.is_empty() {
        let mean = word_scores.iter().sum::<f32>() / word_scores.len() as f32;
        let min_word = word_scores.iter().copied().fold(1.0_f32, f32::min);
        // Weight by the weakest content word so a single misheard word (e.g. "cane"
        // instead of "came") inside an otherwise fluent sentence still flags for review.
        0.35 * mean + 0.65 * min_word
    } else if !fallback_probs.is_empty() {
        fallback_probs.iter().sum::<f32>() / fallback_probs.len() as f32
    } else {
        return (None, vec![]);
    };

    let adjusted = if no_speech_prob.is_finite() && no_speech_prob > 0.6 {
        base * (1.0 - no_speech_prob).clamp(0.0, 1.0)
    } else {
        base
    };
    (Some(adjusted.clamp(0.0, 1.0)), low_words)
}

/// Remap a Whisper segment emitted on a packed audio batch back onto the original
/// window timeline, splitting across `PackedSpan` boundaries when necessary so a
/// cue never bridges a silent gap, and attaching a calibrated confidence score.
pub fn remap_packed_segment(
    spans: &[PackedSpan],
    seg_start_ms: i64,
    seg_end_ms: i64,
    text: &str,
    tokens: &[PackedToken],
    no_speech_prob: f32,
) -> Vec<Cue> {
    let trimmed = text.trim();
    if trimmed.is_empty() || spans.is_empty() || seg_end_ms <= seg_start_ms {
        return vec![];
    }
    let (overall_conf, overall_low_words) = analyze_confidence(tokens, no_speech_prob);
    let mut overlapping: Vec<&PackedSpan> = spans
        .iter()
        .filter(|s| s.packed_end_ms > seg_start_ms && s.packed_start_ms < seg_end_ms)
        .collect();
    if overlapping.is_empty() {
        let mid = (seg_start_ms + seg_end_ms) / 2;
        if let Some(nearest) = spans.iter().min_by_key(|s| {
            if mid < s.packed_start_ms {
                s.packed_start_ms - mid
            } else if mid > s.packed_end_ms {
                mid - s.packed_end_ms
            } else {
                0
            }
        }) {
            overlapping.push(nearest);
        } else {
            return vec![];
        }
    }
    if overlapping.len() == 1 {
        let s = overlapping[0];
        // Tighten start/end using spoken token timestamps when Whisper's segment-level
        // start is anchored at 0.00 during leading silence, music, or breath.
        let mut raw_start = seg_start_ms;
        let mut raw_end = seg_end_ms;
        let spoken_bounds = tokens
            .iter()
            .filter(|t| {
                t.end_ms > t.start_ms
                    && t.start_ms >= seg_start_ms
                    && t.end_ms <= seg_end_ms
                    && t.text.chars().any(char::is_alphanumeric)
            })
            .fold(None::<(i64, i64)>, |acc, t| match acc {
                Some((lo, hi)) => Some((lo.min(t.start_ms), hi.max(t.end_ms))),
                None => Some((t.start_ms, t.end_ms)),
            });
        if let Some((tok_start, tok_end)) = spoken_bounds {
            if tok_start > raw_start && tok_start < raw_end {
                raw_start = tok_start;
            }
            if tok_end > raw_start && tok_end < raw_end {
                raw_end = (tok_end + 120).min(raw_end);
            }
        }
        let mut cue = Cue::new(
            map_packed_time(s, raw_start),
            map_packed_time(s, raw_end),
            trimmed,
        );
        cue.confidence = overall_conf;
        cue.low_confidence_words = overall_low_words;
        return if bound_to_speech(&mut cue, s.orig_start_ms, s.orig_end_ms) {
            vec![cue]
        } else {
            vec![]
        };
    }
    // Segment crossed a silence separator between multiple packed spans.
    // Prefer token-level timestamps when available to keep exact word boundaries.
    if !tokens.is_empty() {
        #[derive(Default, Clone)]
        struct SpanGroup {
            bounds: Option<(i64, i64)>,
            text: String,
            tokens: Vec<PackedToken>,
        }
        let mut grouped = vec![SpanGroup::default(); overlapping.len()];
        for tok in tokens {
            if tok.text.is_empty() {
                continue;
            }
            let mid = (tok.start_ms + tok.end_ms) / 2;
            let idx = overlapping
                .iter()
                .enumerate()
                .min_by_key(|(_, s)| {
                    if mid < s.packed_start_ms {
                        s.packed_start_ms - mid
                    } else if mid > s.packed_end_ms {
                        mid - s.packed_end_ms
                    } else {
                        0
                    }
                })
                .map(|(i, _)| i)
                .unwrap_or(0);
            let entry = &mut grouped[idx];
            entry.bounds = Some(match entry.bounds {
                Some((lo, hi)) => (lo.min(tok.start_ms), hi.max(tok.end_ms)),
                None => (tok.start_ms, tok.end_ms),
            });
            entry.text.push_str(&tok.text);
            entry.tokens.push(tok.clone());
        }
        let mut cues = Vec::new();
        for (s, group) in overlapping.iter().zip(grouped) {
            let text = group.text.trim();
            if text.is_empty() {
                continue;
            }
            let (raw_s, raw_e) = group.bounds.unwrap_or((
                seg_start_ms.max(s.packed_start_ms),
                seg_end_ms.min(s.packed_end_ms),
            ));
            let mut cue = Cue::new(
                map_packed_time(s, raw_s.max(s.packed_start_ms)),
                map_packed_time(s, raw_e.min(s.packed_end_ms)),
                text,
            );
            let (group_conf, group_low_words) = analyze_confidence(&group.tokens, no_speech_prob);
            cue.confidence = group_conf.or(overall_conf);
            cue.low_confidence_words = group_low_words;
            if bound_to_speech(&mut cue, s.orig_start_ms, s.orig_end_ms) {
                cues.push(cue);
            }
        }
        if !cues.is_empty() {
            return cues;
        }
    }
    // Fallback without usable token timestamps: split proportionally across overlapping spans.
    let mut temp_cues: Vec<Cue> = overlapping
        .iter()
        .filter_map(|s| {
            let mut cue = Cue::new(
                map_packed_time(s, seg_start_ms.max(s.packed_start_ms)),
                map_packed_time(s, seg_end_ms.min(s.packed_end_ms)),
                "x",
            );
            cue.confidence = overall_conf;
            bound_to_speech(&mut cue, s.orig_start_ms, s.orig_end_ms).then_some(cue)
        })
        .collect();
    if temp_cues.is_empty() {
        return vec![];
    }
    let refs: Vec<&Cue> = temp_cues.iter().collect();
    let parts = distribute_translation(trimmed, &refs);
    for (cue, part) in temp_cues.iter_mut().zip(parts) {
        cue.source_text = part.replace('\n', " ");
    }
    temp_cues
        .into_iter()
        .filter(|c| !c.source_text.trim().is_empty())
        .collect()
}

pub fn annotate(cue: &mut Cue) {
    cue.warnings.clear();
    let seconds = (cue.end_ms - cue.start_ms).max(1) as f64 / 1000.;
    if cue.source_text.graphemes(true).count() as f64 / seconds > 22. {
        cue.warnings.push("Fast reading speed".into());
    }
    if cue.source_text.lines().any(|s| s.width() > 42) {
        cue.warnings.push("Long subtitle line".into());
    }
    if cue.source_text.lines().count() > 2 {
        cue.warnings.push("More than two lines".into());
    }
    if seconds > 7. {
        cue.warnings.push("Long cue".into());
    }
    if cue.confidence.is_some_and(|c| c < LOW_CONFIDENCE_THRESHOLD) {
        cue.warnings.push("Review recognition".into());
    }
}

pub fn wrap_text(text: &str, width: usize) -> String {
    let mut output = String::new();
    let mut line_width = 0;
    for segment in text.split_word_bounds() {
        if segment == "\n" {
            output.push('\n');
            line_width = 0;
            continue;
        }
        if segment.trim().is_empty() {
            if line_width > 0 && line_width < width {
                output.push(' ');
                line_width += 1;
            }
            continue;
        }
        if segment.width() <= width && line_width > 0 && line_width + segment.width() > width {
            while output.ends_with(' ') {
                output.pop();
            }
            output.push('\n');
            line_width = 0;
        }
        for g in segment.graphemes(true) {
            if g == "\n" {
                output.push('\n');
                line_width = 0;
                continue;
            }
            let w = g.width();
            if line_width + w > width && line_width > 0 {
                output.push('\n');
                line_width = 0;
            }
            if line_width == 0 && g.trim().is_empty() {
                continue;
            }
            output.push_str(g);
            line_width += w;
        }
    }
    output
}

/// Windows overlap by two seconds. Only retain the part owned by this window;
/// suppress repeated boundary segments without erasing repeated speech elsewhere.
pub fn reconcile(
    existing: &mut Vec<Cue>,
    incoming: Vec<Cue>,
    base_ms: i64,
    owned_end: i64,
    duration: i64,
) {
    for mut cue in incoming {
        cue.start_ms += base_ms;
        cue.end_ms += base_ms;
        if cue.start_ms >= owned_end || cue.end_ms <= 0 || cue.start_ms >= duration {
            continue;
        }
        cue.start_ms = cue.start_ms.max(0);
        cue.end_ms = cue.end_ms.min(duration);
        if let Some(last) = existing.last() {
            if cue.start_ms < last.end_ms && cue.source_text.trim() == last.source_text.trim() {
                continue;
            }
            cue.start_ms = cue.start_ms.max(last.end_ms);
        }
        if cue.end_ms <= cue.start_ms || cue.source_text.trim().is_empty() {
            continue;
        }
        cue.source_text = wrap_text(cue.source_text.trim(), 42);
        annotate(&mut cue);
        existing.push(cue);
    }
}

pub fn translation_groups(cues: &[Cue]) -> Vec<Vec<usize>> {
    let mut groups = Vec::new();
    let mut group: Vec<usize> = Vec::new();
    let mut chars = 0;
    for (i, cue) in cues.iter().enumerate() {
        let language_change = group
            .last()
            .is_some_and(|&j| cues[j].source_language != cue.source_language);
        let pause = group
            .last()
            .is_some_and(|&j| cue.start_ms - cues[j].end_ms > 800);
        if !group.is_empty()
            && (chars + cue.source_text.len() > 600 || group.len() >= 6 || language_change || pause)
        {
            groups.push(std::mem::take(&mut group));
            chars = 0;
        }
        group.push(i);
        chars += cue.source_text.len();
        if cue
            .source_text
            .trim_end()
            .ends_with(['.', '!', '?', '。', '！', '？', '؟'])
        {
            groups.push(std::mem::take(&mut group));
            chars = 0;
        }
    }
    if !group.is_empty() {
        groups.push(group);
    }
    groups
}

/// Preserve timing exactly; prefer word/punctuation boundaries around duration-
/// proportional splits. CJK uses grapheme boundaries when spaces are absent.
pub fn distribute_translation(text: &str, cues: &[&Cue]) -> Vec<String> {
    if cues.is_empty() {
        return vec![];
    }
    let units: Vec<&str> = if text.split_whitespace().count() >= cues.len() {
        text.split_word_bounds().collect()
    } else {
        text.graphemes(true).collect()
    };
    let total: i64 = cues.iter().map(|c| c.end_ms - c.start_ms).sum();
    let mut elapsed = 0;
    let mut start = 0;
    let mut result = Vec::new();
    for (i, cue) in cues.iter().enumerate() {
        elapsed += cue.end_ms - cue.start_ms;
        let mut end = if i + 1 == cues.len() {
            units.len()
        } else {
            ((units.len() as f64 * elapsed as f64 / total.max(1) as f64).round() as usize)
                .max(start)
                .min(units.len())
        };
        while end < units.len() && units[end].trim().is_empty() {
            end += 1;
        }
        result.push(wrap_text(units[start..end].concat().trim(), 42));
        start = end;
    }
    result
}

pub fn track_subtitles(
    snapshot: &ProjectSnapshot,
    language: &str,
    bilingual: bool,
) -> Result<Vec<Subtitle>> {
    let track = if language == "source" {
        None
    } else {
        Some(
            snapshot
                .tracks
                .iter()
                .find(|t| t.language == language)
                .context("Translation track not found")?,
        )
    };
    snapshot.cues.iter().map(|cue| {
        let text = match track {
            None => cue.source_text.clone(),
            Some(track) => {
                let translated = track.cues.iter().find(|t| t.cue_id == cue.id).context("Track is incomplete; translate or edit missing cues before exporting")?;
                ensure!(!translated.stale, "Translation is stale; review and save it, or regenerate it before exporting");
                if bilingual { format!("{}\n{}", cue.source_text.replace('\n'," "),translated.text.replace('\n'," ")) } else { translated.text.clone() }
            }
        };
        let speaker_meta = cue
            .speaker_ids
            .iter()
            .find_map(|sid| {
                snapshot
                    .speakers
                    .iter()
                    .find(|s| s.id == *sid && s.color.is_some())
            })
            .or_else(|| {
                cue.speaker_ids
                    .first()
                    .and_then(|sid| snapshot.speakers.iter().find(|s| s.id == *sid))
            });
        Ok(Subtitle {
            start_ms: cue.start_ms,
            end_ms: cue.end_ms,
            text,
            speaker: speaker_meta.map(|s| s.label.clone()),
            color: speaker_meta.and_then(|s| s.color.clone()),
        })
    }).collect()
}
fn hex_to_ass_color(hex: &str) -> Result<String> {
    let norm = normalize_hex_color(hex)?;
    let r = &norm[1..3];
    let g = &norm[3..5];
    let b = &norm[5..7];
    Ok(format!("&H00{b}{g}{r}"))
}
fn ass_color_to_hex(ass: &str) -> Option<String> {
    let raw = ass
        .trim()
        .strip_prefix("&H")
        .or_else(|| ass.trim().strip_prefix("&h"))?;
    let hex = if raw.len() == 8 {
        &raw[2..]
    } else if raw.len() == 6 {
        raw
    } else {
        return None;
    };
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let b = &hex[0..2];
    let g = &hex[2..4];
    let r = &hex[4..6];
    Some(format!("#{r}{g}{b}").to_ascii_uppercase())
}
fn sanitize_ass_field(raw: &str) -> String {
    raw.chars()
        .filter(|&c| c != ',' && c != '\n' && c != '\r' && !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}
fn timestamp(ms: i64, ass: bool) -> String {
    let h = ms / 3_600_000;
    let m = ms / 60_000 % 60;
    let s = ms / 1000 % 60;
    if ass {
        format!("{h}:{m:02}:{s:02}.{:02}", ms % 1000 / 10)
    } else {
        format!("{h:02}:{m:02}:{s:02},{:03}", ms % 1000)
    }
}
fn timestamp_vtt(ms: i64) -> String {
    let h = ms / 3_600_000;
    let m = ms / 60_000 % 60;
    let s = ms / 1000 % 60;
    format!("{h:02}:{m:02}:{s:02}.{:03}", ms % 1000)
}
fn parse_time(s: &str, ass: bool) -> Result<i64> {
    let parts: Vec<&str> = s.trim().split([':', ',', '.']).collect();
    let (h, m, sec, f) = if parts.len() == 3 && !ass {
        // WebVTT short form: MM:SS.mmm
        (
            0i64,
            parts[0].parse::<i64>()?,
            parts[1].parse::<i64>()?,
            parts[2].parse::<i64>()?,
        )
    } else {
        ensure!(parts.len() == 4, "Invalid subtitle timestamp");
        (
            parts[0].parse::<i64>()?,
            parts[1].parse::<i64>()?,
            parts[2].parse::<i64>()?,
            parts[3].parse::<i64>()?,
        )
    };
    ensure!(h < i64::MAX / 3_600_000, "Timestamp is too large");
    ensure!(
        h >= 0
            && (0..60).contains(&m)
            && (0..60).contains(&sec)
            && (0..if ass { 100 } else { 1000 }).contains(&f),
        "Invalid timestamp component"
    );
    Ok(h * 3_600_000 + m * 60_000 + sec * 1000 + f * if ass { 10 } else { 1 })
}
fn escape_ass(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('{', "\\{")
        .replace('}', "\\}")
        .replace('\n', "\\N")
        .replace('\r', "")
}
fn unescape_ass(s: &str) -> Result<String> {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('N' | 'n') => out.push('\n'),
                Some(c @ ('\\' | '{' | '}')) => out.push(c),
                Some('h') => out.push(' '),
                Some(c) => {
                    out.push('\\');
                    out.push(c)
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    Ok(out)
}
pub fn is_rtl_language(code: &str) -> bool {
    matches!(
        code.trim().to_ascii_lowercase().as_str(),
        "he" | "iw" | "ar" | "fa" | "ur" | "yi"
    )
}
fn has_rtl_chars(line: &str) -> bool {
    line.chars().any(|c| {
        matches!(
            c as u32,
            0x0590..=0x05FF | 0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF
        )
    })
}
/// Anchor RTL lines (Hebrew, Arabic, Persian, Urdu) with Unicode Right-to-Left Marks (RLM)
/// so neutral punctuation (., ?, !, ", -) stays on the correct visual side across players
/// while leaving LTR lines (e.g. English in bilingual ASS) untouched.
pub fn apply_rtl_bidi(text: &str) -> String {
    text.split('\n')
        .map(|line| {
            let clean = line.trim_end_matches('\r');
            if has_rtl_chars(clean) {
                let mut out = String::with_capacity(clean.len() + 6);
                if !clean.starts_with('\u{200F}') {
                    out.push('\u{200F}');
                }
                out.push_str(clean);
                if !clean.ends_with('\u{200F}') {
                    out.push('\u{200F}');
                }
                out
            } else {
                clean.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
fn formatted_export_text(text: &str, style: &ExportStyle) -> String {
    let clean = text.replace('\r', "");
    if style.rtl_fix {
        apply_rtl_bidi(&clean)
    } else {
        clean
    }
}
pub fn serialize(cues: &[Subtitle], format: &str, style: &ExportStyle) -> Result<String> {
    ensure!(!cues.is_empty(), "No subtitles to export");
    for cue in cues {
        ensure!(
            cue.start_ms >= 0 && cue.end_ms > cue.start_ms,
            "Invalid cue interval"
        );
        ensure!(!cue.text.contains('\0'), "NUL is not valid subtitle text");
    }
    match format {
        "srt" => {
            let mut out = String::new();
            for (i, c) in cues.iter().enumerate() {
                ensure!(!c.text.contains("\n\n"),"SRT cannot preserve blank lines inside a cue; remove the blank line or use ASS");
                out.push_str(&format!(
                    "{}\n{} --> {}\n{}\n\n",
                    i + 1,
                    timestamp(c.start_ms, false),
                    timestamp(c.end_ms, false),
                    formatted_export_text(&c.text, style)
                ));
            }
            Ok(out)
        }
        "vtt" => {
            let mut out = String::from("WEBVTT\n\n");
            for c in cues {
                ensure!(!c.text.contains("\n\n"), "WebVTT cannot preserve blank lines inside a cue; remove the blank line or use ASS");
                out.push_str(&format!(
                    "{} --> {}\n{}\n\n",
                    timestamp_vtt(c.start_ms),
                    timestamp_vtt(c.end_ms),
                    formatted_export_text(&c.text, style)
                ));
            }
            Ok(out)
        }
        "ass" => {
            ensure!(
                !style.font.contains([',', '\n', '\r']) && !style.font.is_empty(),
                "Invalid ASS font name"
            );
            ensure!(
                (1..=9).contains(&style.alignment) && (8..=200).contains(&style.font_size),
                "Invalid subtitle style"
            );
            let mut out=format!("[Script Info]\nScriptType: v4.00+\nPlayResX: 1920\nPlayResY: 1080\nWrapStyle: 0\nScaledBorderAndShadow: yes\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,{},{},&H00FFFFFF,&H00FFFFFF,&H00000000,&H80000000,0,0,0,0,100,100,0,0,1,2,1,{},40,40,45,1\n",style.font,style.font_size,style.alignment);
            let mut style_map: std::collections::BTreeMap<(String, String), String> =
                std::collections::BTreeMap::new();
            let mut used_names: std::collections::HashSet<String> =
                ["Default".to_string()].into_iter().collect();
            for c in cues {
                if let Some(ref raw_color) = c.color {
                    let norm_color = normalize_hex_color(raw_color)?;
                    let label = c
                        .speaker
                        .as_deref()
                        .map(sanitize_ass_field)
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "Speaker".into());
                    let key = (label.clone(), norm_color.clone());
                    if let std::collections::btree_map::Entry::Vacant(slot) = style_map.entry(key) {
                        let base: String = label
                            .chars()
                            .map(|ch| {
                                if ch.is_alphanumeric() || ch == '_' || ch == '-' {
                                    ch
                                } else {
                                    '_'
                                }
                            })
                            .collect();
                        let mut name = if base.is_empty() || base.eq_ignore_ascii_case("Default") {
                            "Speaker".into()
                        } else {
                            base
                        };
                        let mut suffix = 2usize;
                        while used_names.contains(&name) {
                            name = format!("{name}_{suffix}");
                            suffix += 1;
                        }
                        used_names.insert(name.clone());
                        let ass_color = hex_to_ass_color(&norm_color)?;
                        out.push_str(&format!(
                            "Style: {},{},{},{},{},&H00000000,&H80000000,0,0,0,0,100,100,0,0,1,2,1,{},40,40,45,1\n",
                            name, style.font, style.font_size, ass_color, ass_color, style.alignment
                        ));
                        slot.insert(name);
                    }
                }
            }
            out.push_str("\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n");
            for c in cues {
                ensure!(
                    c.end_ms / 10 > c.start_ms / 10,
                    "ASS requires a duration of at least one centisecond"
                );
                let speaker_field = c
                    .speaker
                    .as_deref()
                    .map(sanitize_ass_field)
                    .unwrap_or_default();
                let style_name = if let Some(ref raw_color) = c.color {
                    let norm_color = normalize_hex_color(raw_color)?;
                    let label = if speaker_field.is_empty() {
                        "Speaker".to_string()
                    } else {
                        speaker_field.clone()
                    };
                    style_map
                        .get(&(label, norm_color))
                        .map(String::as_str)
                        .unwrap_or("Default")
                } else {
                    "Default"
                };
                out.push_str(&format!(
                    "Dialogue: 0,{},{},{},{},0,0,0,,{}\n",
                    timestamp(c.start_ms, true),
                    timestamp(c.end_ms, true),
                    style_name,
                    speaker_field,
                    escape_ass(&formatted_export_text(&c.text, style))
                ));
            }
            Ok(out)
        }
        _ => bail!("Unsupported export format: {format}"),
    }
}
pub fn parse(text: &str, format: &str) -> Result<Vec<Subtitle>> {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut result = Vec::new();
    match format {
        "srt" => {
            for block in text.trim().split("\n\n") {
                if block.trim().is_empty() {
                    continue;
                }
                let mut lines = block.lines().skip_while(|l| l.trim().is_empty());
                let first = lines.next().context("Missing cue number")?;
                let timing = if first.contains(" --> ") {
                    first
                } else {
                    first.trim().parse::<u32>()?;
                    lines.next().context("Missing timing")?
                };
                let (start, end_raw) = timing.split_once(" --> ").context("Invalid SRT timing")?;
                let end = end_raw.split_whitespace().next().unwrap_or(end_raw);
                result.push(Subtitle {
                    start_ms: parse_time(start, false)?,
                    end_ms: parse_time(end, false)?,
                    text: lines.collect::<Vec<_>>().join("\n"),
                    speaker: None,
                    color: None,
                });
            }
        }
        "vtt" => {
            for block in text.trim().split("\n\n") {
                let trimmed = block.trim();
                if trimmed.is_empty()
                    || trimmed.starts_with("WEBVTT")
                    || trimmed.starts_with("NOTE")
                    || trimmed.starts_with("STYLE")
                    || trimmed.starts_with("REGION")
                {
                    continue;
                }
                let mut lines = trimmed.lines();
                let first = lines.next().context("Missing WebVTT timing")?;
                let timing = if first.contains(" --> ") {
                    first
                } else {
                    lines.next().context("Missing WebVTT timing")?
                };
                let (start, end_raw) = timing
                    .split_once(" --> ")
                    .context("Invalid WebVTT timing")?;
                let end = end_raw.split_whitespace().next().unwrap_or(end_raw);
                result.push(Subtitle {
                    start_ms: parse_time(start, false)?,
                    end_ms: parse_time(end, false)?,
                    text: lines.collect::<Vec<_>>().join("\n"),
                    speaker: None,
                    color: None,
                });
            }
        }
        "ass" => {
            let mut style_colors: std::collections::HashMap<String, String> =
                std::collections::HashMap::new();
            for line in text.lines().filter_map(|l| l.strip_prefix("Style: ")) {
                let fields: Vec<_> = line.split(',').collect();
                if fields.len() >= 4 {
                    let name = fields[0].trim();
                    if name != "Default" {
                        if let Some(hex) = ass_color_to_hex(fields[3]) {
                            style_colors.insert(name.to_string(), hex);
                        }
                    }
                }
            }
            for line in text.lines().filter_map(|l| l.strip_prefix("Dialogue: ")) {
                let fields: Vec<_> = line.splitn(10, ',').collect();
                ensure!(fields.len() == 10, "Malformed ASS event");
                let style_name = fields[3].trim();
                let speaker = {
                    let n = fields[4].trim();
                    (!n.is_empty()).then(|| n.to_string())
                };
                result.push(Subtitle {
                    start_ms: parse_time(fields[1], true)?,
                    end_ms: parse_time(fields[2], true)?,
                    text: unescape_ass(fields[9])?,
                    speaker,
                    color: style_colors.get(style_name).cloned(),
                });
            }
        }
        _ => bail!("Unsupported subtitle format"),
    }
    ensure!(!result.is_empty(), "Subtitle file has no cues");
    for c in &result {
        ensure!(
            c.start_ms >= 0 && c.end_ms > c.start_ms,
            "Invalid subtitle interval"
        );
    }
    Ok(result)
}

pub fn export_verified(
    path: &Path,
    cues: &[Subtitle],
    format: &str,
    style: &ExportStyle,
) -> Result<()> {
    ensure!(
        !path.exists(),
        "Export destination already exists; choose a new filename"
    );
    let text = serialize(cues, format, style)?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent)?;
    let tmp = parent.join(format!(".{}.partial", new_id()));
    let result = (|| -> Result<()> {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        let parsed = parse(&std::fs::read_to_string(&tmp)?, format)?;
        ensure!(
            parsed.len() == cues.len(),
            "Export validation failed: cue count changed"
        );
        for (expected, actual) in cues.iter().zip(&parsed) {
            let precision = if format == "ass" { 10 } else { 1 };
            ensure!(
                expected.start_ms / precision == actual.start_ms / precision
                    && expected.end_ms / precision == actual.end_ms / precision
                    && formatted_export_text(&expected.text, style) == actual.text,
                "Export round-trip validation failed"
            );
        }
        // Hard-link publication fails rather than overwriting a concurrently created file.
        std::fs::hard_link(&tmp, path)?;
        Ok(())
    })();
    let _ = std::fs::remove_file(tmp);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_timestamps_return_errors_without_panicking() {
        assert!(parse(
            "1\n9223372036854775807:00:00,000 --> 01:00:00,000\ntext\n",
            "srt"
        )
        .is_err());
        assert!(parse("1\n00:99:00,000 --> 01:00:00,000\ntext\n", "srt").is_err());
    }
    #[test]
    fn unicode_and_literal_ass_round_trip() {
        let cues = vec![Subtitle {
            start_ms: 1234,
            end_ms: 5678,
            text: "你好，世界\nمرحبا {\\pos(1,2)} literal \\N".into(),
            speaker: None,
            color: None,
        }];
        for format in ["srt", "ass"] {
            let got = parse(
                &serialize(&cues, format, &ExportStyle::default()).unwrap(),
                format,
            )
            .unwrap();
            assert_eq!(got[0].text, cues[0].text);
            assert!((got[0].start_ms - cues[0].start_ms).abs() < 10);
        }
    }
    #[test]
    fn overlap_does_not_duplicate_boundary() {
        let mut cues = vec![Cue::new(0, 29000, "first")];
        reconcile(
            &mut cues,
            vec![Cue::new(0, 2000, "first"), Cue::new(2000, 6000, "second")],
            28000,
            58000,
            90000,
        );
        assert_eq!(cues.len(), 2);
        assert_eq!(cues[1].start_ms, 30000);
    }
    #[test]
    fn cjk_splitting_preserves_text() {
        let a = Cue::new(0, 1000, "a");
        let b = Cue::new(1000, 3000, "b");
        let split = distribute_translation("你好世界欢迎来到这里", &[&a, &b]);
        assert_eq!(split.len(), 2);
        assert_eq!(split.concat(), "你好世界欢迎来到这里");
    }
    #[test]
    fn wrapping_never_splits_a_normal_word() {
        let source="And so my fellow Americans ask not what your country can do for you, ask what you can do for your country.";
        let wrapped = wrap_text(source, 42);
        assert_eq!(
            wrapped.split_whitespace().collect::<Vec<_>>(),
            source.split_whitespace().collect::<Vec<_>>()
        );
        assert!(wrapped.lines().all(|line| line.width() <= 42));
    }
    #[test]
    fn no_clobber_and_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("字幕.srt");
        let c = vec![Subtitle {
            start_ms: 0,
            end_ms: 1000,
            text: "test".into(),
            speaker: None,
            color: None,
        }];
        export_verified(&p, &c, "srt", &ExportStyle::default()).unwrap();
        assert!(export_verified(&p, &c, "srt", &ExportStyle::default()).is_err());
    }
    #[test]
    fn ass_export_preserves_per_speaker_colors() {
        let cues = vec![
            Subtitle {
                start_ms: 1000,
                end_ms: 3000,
                text: "Hello from Alice".into(),
                speaker: Some("Alice".into()),
                color: Some("#FF8800".into()),
            },
            Subtitle {
                start_ms: 3500,
                end_ms: 5500,
                text: "Hi from Bob".into(),
                speaker: Some("Bob".into()),
                color: Some("#74C0FC".into()),
            },
            Subtitle {
                start_ms: 6000,
                end_ms: 8000,
                text: "Default color line".into(),
                speaker: None,
                color: None,
            },
        ];
        let ass = serialize(&cues, "ass", &ExportStyle::default()).unwrap();
        assert!(ass.contains("Style: Alice,Arial,42,&H000088FF,&H000088FF"));
        assert!(ass.contains("Style: Bob,Arial,42,&H00FCC074,&H00FCC074"));
        assert!(
            ass.contains("Dialogue: 0,0:00:01.00,0:00:03.00,Alice,Alice,0,0,0,,Hello from Alice")
        );
        assert!(ass.contains("Dialogue: 0,0:00:03.50,0:00:05.50,Bob,Bob,0,0,0,,Hi from Bob"));
        assert!(
            ass.contains("Dialogue: 0,0:00:06.00,0:00:08.00,Default,,0,0,0,,Default color line")
        );
        let parsed = parse(&ass, "ass").unwrap();
        assert_eq!(parsed[0].color.as_deref(), Some("#FF8800"));
        assert_eq!(parsed[0].speaker.as_deref(), Some("Alice"));
        assert_eq!(parsed[1].color.as_deref(), Some("#74C0FC"));
        assert_eq!(parsed[2].color, None);
        let dir = tempfile::tempdir().unwrap();
        export_verified(
            &dir.path().join("speakers.ass"),
            &cues,
            "ass",
            &ExportStyle::default(),
        )
        .unwrap();
    }
    #[test]
    fn first_subtitle_tightens_leading_silence_from_token_timestamps() {
        let batches = pack_speech_spans(&[(350, 2240)], 10000, 120, 600, 29500);
        let spans = &batches[0];
        let tokens = vec![
            PackedToken {
                start_ms: 730,
                end_ms: 860,
                text: "And".into(),
                probability: 0.90,
            },
            PackedToken {
                start_ms: 860,
                end_ms: 1800,
                text: " so my fellow Americans".into(),
                probability: 0.94,
            },
        ];
        // Whisper anchors segment 0 to 0..2000, but first spoken word starts at 730ms.
        let cues =
            remap_packed_segment(spans, 0, 2000, "And so my fellow Americans", &tokens, 0.05);
        assert_eq!(cues.len(), 1);
        // clip_start_ms = 230, so 230 + 730 = 960ms instead of 350ms!
        assert_eq!(cues[0].start_ms, 960);
    }
    #[test]
    fn pack_speech_spans_batches_and_preserves_silent_gaps() {
        // Two 11s speech segments separated by 4s silence inside a 32s window.
        let batches = pack_speech_spans(&[(3000, 14000), (18000, 29000)], 32000, 100, 300, 29500);
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].len(), 2);
        let spans = &batches[0];
        assert_eq!(
            (spans[0].packed_start_ms, spans[0].packed_end_ms),
            (0, 11200)
        );
        assert_eq!(
            (spans[1].packed_start_ms, spans[1].packed_end_ms),
            (11500, 22700)
        );
        // Single-span cue maps cleanly back to the second speech region.
        let second = remap_packed_segment(
            spans,
            11600,
            15600,
            "Second part",
            &[PackedToken {
                start_ms: 11600,
                end_ms: 15600,
                text: "Second part".into(),
                probability: 0.92,
            }],
            0.05,
        );
        assert_eq!(second.len(), 1);
        assert_eq!((second[0].start_ms, second[0].end_ms), (18000, 22000));
        assert!((second[0].confidence.unwrap() - 0.92).abs() < 1e-4);
        // A cue bridging the separator splits cleanly via tokens without crossing [14000, 18000].
        let tokens = vec![
            PackedToken {
                start_ms: 10500,
                end_ms: 11100,
                text: "First".into(),
                probability: 0.88,
            },
            PackedToken {
                start_ms: 11600,
                end_ms: 12200,
                text: " Second".into(),
                probability: 0.42,
            },
        ];
        let mut bridged = remap_packed_segment(spans, 10500, 12200, "First Second", &tokens, 0.1);
        assert_eq!(bridged.len(), 2);
        assert!(bridged[0].end_ms <= 14000);
        assert!(bridged[1].start_ms >= 18000);
        assert_eq!(bridged[0].source_text, "First");
        assert_eq!(bridged[1].source_text, "Second");
        assert!(bridged[0].confidence.unwrap() > LOW_CONFIDENCE_THRESHOLD);
        assert!(bridged[1].confidence.unwrap() < LOW_CONFIDENCE_THRESHOLD);
        annotate(&mut bridged[1]);
        assert!(bridged[1]
            .warnings
            .iter()
            .any(|w| w == "Review recognition"));
        // Long continuous speech (> max_batch_ms) splits into separate batches.
        let long = pack_speech_spans(&[(0, 65000)], 65000, 100, 300, 29500);
        assert!(long.len() >= 3);
        assert!(long
            .iter()
            .all(|b| b.last().unwrap().packed_end_ms <= 29500));
    }
    #[test]
    fn single_low_confidence_word_flags_sentence_but_punctuation_does_not() {
        let mk = |text: &str, p: f32| PackedToken {
            start_ms: 0,
            end_ms: 100,
            text: text.into(),
            probability: p,
        };
        // Low-confidence punctuation in an otherwise confident sentence should NOT flag.
        let clean = vec![
            mk("Dude", 0.95),
            mk(",", 0.30),
            mk(" I", 0.94),
            mk(" came", 0.93),
            mk(" straight", 0.96),
            mk(" here", 0.95),
            mk(".", 0.35),
        ];
        let (clean_conf, clean_low) = analyze_confidence(&clean, 0.05);
        let clean_conf = clean_conf.unwrap();
        assert!(clean_conf > 0.85, "clean_conf was {clean_conf}");
        assert!(clean_low.is_empty(), "clean_low was {clean_low:?}");

        // A single low-confidence content word ("cane") inside a long fluent sentence MUST flag.
        let misheard = vec![
            mk("Dude", 0.95),
            mk(",", 0.40),
            mk(" I", 0.95),
            mk("'m", 0.90),
            mk(" cane", 0.35),
            mk(" straight", 0.96),
            mk(" here", 0.95),
            mk(",", 0.45),
            mk(" man", 0.94),
            mk(".", 0.50),
            mk(" They", 0.97),
            mk(" messed", 0.95),
            mk(" up", 0.96),
            mk(" with", 0.95),
            mk(" the", 0.98),
            mk(" paper", 0.96),
            mk("work", 0.97),
            mk(".", 0.50),
        ];
        let (misheard_conf, misheard_low) = analyze_confidence(&misheard, 0.05);
        let misheard_conf = misheard_conf.unwrap();
        assert!(
            misheard_conf < LOW_CONFIDENCE_THRESHOLD,
            "misheard_conf {misheard_conf} should be below {LOW_CONFIDENCE_THRESHOLD}"
        );
        assert_eq!(misheard_low, vec!["cane".to_string()]);
    }
    #[test]
    fn rtl_bidi_anchors_hebrew_lines_only_and_round_trips() {
        let bilingual = "Hello world!\nשלום עולם!";
        let fixed = apply_rtl_bidi(bilingual);
        let lines: Vec<_> = fixed.lines().collect();
        assert_eq!(lines[0], "Hello world!");
        assert_eq!(lines[1], "\u{200F}שלום עולם!\u{200F}");

        let cues = vec![Subtitle {
            start_ms: 1000,
            end_ms: 3000,
            text: bilingual.into(),
            speaker: None,
            color: None,
        }];
        let style = ExportStyle {
            rtl_fix: true,
            ..ExportStyle::default()
        };
        let dir = tempfile::tempdir().unwrap();
        export_verified(&dir.path().join("rtl.srt"), &cues, "srt", &style).unwrap();
        export_verified(&dir.path().join("rtl.ass"), &cues, "ass", &style).unwrap();
        export_verified(&dir.path().join("rtl.vtt"), &cues, "vtt", &style).unwrap();
    }
    #[test]
    fn vtt_export_and_short_timestamp_import_round_trip() {
        let cues = vec![
            Subtitle {
                start_ms: 1250,
                end_ms: 4500,
                text: "Hello WebVTT!".into(),
                speaker: None,
                color: None,
            },
            Subtitle {
                start_ms: 61_000,
                end_ms: 65_250,
                text: "Line one\nLine two".into(),
                speaker: None,
                color: None,
            },
        ];
        let vtt = serialize(&cues, "vtt", &ExportStyle::default()).unwrap();
        assert!(vtt.starts_with("WEBVTT\n\n"));
        assert!(vtt.contains("00:00:01.250 --> 00:00:04.500"));
        let parsed = parse(&vtt, "vtt").unwrap();
        assert_eq!(parsed, cues);
        // Short MM:SS.mmm WebVTT with NOTE block & cue settings also parses cleanly.
        let external =
            "WEBVTT\n\nNOTE comment\n\n01:02.500 --> 01:05.000 align:start\nShort form\n";
        let ext = parse(external, "vtt").unwrap();
        assert_eq!(ext.len(), 1);
        assert_eq!(ext[0].start_ms, 62_500);
        assert_eq!(ext[0].end_ms, 65_000);
        assert_eq!(ext[0].text, "Short form");
    }
}
