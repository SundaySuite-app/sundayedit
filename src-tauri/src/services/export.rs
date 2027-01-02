//! Writing the captions as files: SRT, VTT, ASS (also what burn-in uses), plain text and Word.
//! Everything here is pure: a project in, text or bytes out.

use crate::error::{AppError, AppResult};
use crate::model::{Caption, Project, Style, Word};
use crate::services::questions::share_time;

/// Longest line in SRT and VTT. Two lines of this is the broadcast norm.
const LINE_CHARS: usize = 42;

/// The project with its captions in another language. Captions without a translation are left
/// out; the UI says so before exporting.
pub fn translated(p: &Project, language: &str) -> AppResult<Project> {
    let t = p
        .translations
        .iter()
        .find(|t| t.language == language)
        .ok_or_else(|| AppError::NotFound {
            entity: "translation",
            id: language.to_string(),
        })?;
    let mut next = p.clone();
    next.language = language.to_string();
    next.captions.retain_mut(|c| {
        let Some(line) = t.lines.iter().find(|l| l.caption_id == c.id) else {
            return false;
        };
        c.words = line
            .text
            .split_whitespace()
            .map(|w| Word::new(w, 0, 1, 100.0))
            .collect();
        share_time(&mut c.words, c.start_ms, c.end_ms);
        !c.words.is_empty()
    });
    Ok(next)
}

// ── SRT and VTT ─────────────────────────────────────────────────────────────

/// Break a caption in two lines of about the same length, the upper one longer if any. Never
/// splits a word.
pub fn two_lines(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let n = text.chars().count();
    if n <= LINE_CHARS || words.len() < 2 {
        return words.join(" ");
    }
    let (mut at, mut best, mut top) = (1, usize::MAX, 0);
    for i in 1..words.len() {
        top += words[i - 1].chars().count() + usize::from(i > 1);
        let bottom = n.saturating_sub(top + 1);
        let cost = top.abs_diff(bottom) * 2 + usize::from(top < bottom);
        if cost < best {
            (at, best) = (i, cost);
        }
    }
    format!("{}\n{}", words[..at].join(" "), words[at..].join(" "))
}

fn clock(ms: i64, separator: char) -> String {
    let ms = ms.max(0);
    format!(
        "{:02}:{:02}:{:02}{separator}{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

pub fn write_srt(p: &Project) -> String {
    let mut out = String::new();
    for (i, c) in p.captions.iter().enumerate() {
        out.push_str(&format!(
            "{}\r\n{} --> {}\r\n{}\r\n\r\n",
            i + 1,
            clock(c.start_ms, ','),
            clock(c.end_ms, ','),
            two_lines(&c.text()).replace('\n', "\r\n"),
        ));
    }
    out
}

pub fn write_vtt(p: &Project) -> String {
    let mut out = String::from("WEBVTT\n\n");
    for c in &p.captions {
        let text = two_lines(&c.text())
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        out.push_str(&format!(
            "{} --> {}\n{text}\n\n",
            clock(c.start_ms, '.'),
            clock(c.end_ms, '.'),
        ));
    }
    out
}

// ── ASS ─────────────────────────────────────────────────────────────────────

/// Height the style sizes are given for. A 4K or a phone video gets text of the same relative
/// size: the shorter side of the picture is what counts.
const REFERENCE: f32 = 1080.0;
/// Free space along the edges, as a share of the picture.
const EDGE: f32 = 0.06;
const HIGHLIGHT: &str = "#FFD84D";

/// "#RRGGBB" or "#RRGGBBAA" → (BBGGRR, transparency 00..FF). White for anything else.
fn ass_colour(hex: &str) -> (String, String) {
    let h = hex.trim_start_matches('#').to_uppercase();
    if !matches!(h.len(), 6 | 8) || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return ("FFFFFF".into(), "00".into());
    }
    let alpha = h
        .get(6..8)
        .and_then(|a| u8::from_str_radix(a, 16).ok())
        .unwrap_or(255);
    (
        format!("{}{}{}", &h[4..6], &h[2..4], &h[..2]),
        format!("{:02X}", 255 - alpha),
    )
}

fn full(hex: &str) -> String {
    let (c, a) = ass_colour(hex);
    format!("&H{a}{c}")
}

fn inline(hex: &str) -> String {
    format!("&H{}&", ass_colour(hex).0)
}

/// Text in an ASS event. Braces start commands there, and a backslash can too.
fn ass_text(s: &str) -> String {
    s.replace('\\', "\u{29F5}")
        .replace('{', "(")
        .replace('}', ")")
        .replace('\n', "\\N")
}

fn ass_clock(ms: i64) -> String {
    let cs = ms.max(0) / 10;
    format!(
        "{}:{:02}:{:02}.{:02}",
        cs / 360_000,
        cs / 6000 % 60,
        cs / 100 % 60,
        cs % 100
    )
}

fn ass_style(s: &Style, w: f32, h: f32) -> String {
    let k = w.min(h) / REFERENCE;
    let px = |v: i32| (v as f32 * k * 10.0).round() / 10.0;
    let column = match s.align_h.as_str() {
        "left" => 1,
        "right" => 3,
        _ => 2,
    };
    let row = match s.align_v.as_str() {
        "top" => 6,
        "middle" => 3,
        _ => 0,
    };
    // Free space beside the text so that it takes up at most `max_width_pct`.
    let spare = (1.0 - s.max_width_pct / 100.0).max(2.0 * EDGE);
    let (left, right) = match column {
        1 => (EDGE, spare - EDGE),
        3 => (spare - EDGE, EDGE),
        _ => (spare / 2.0, spare / 2.0),
    };
    // Style 4 draws one box behind the whole caption, in BackColour.
    let (border, outline, shadow, back) = match &s.background_color {
        Some(c) => (4, 0.0, px(s.background_padding_px.max(6)), full(c)),
        None => (
            1,
            px(s.outline_width_px),
            px(s.shadow_offset_y),
            full(&s.shadow_color),
        ),
    };
    format!(
        "Style: Default,{font},{size},{fg},{fg},{line},{back},{bold},{italic},0,0,100,100,\
         {spacing},0,{border},{outline},{shadow},{align},{left},{right},{vertical},1\n",
        font = s.font_family.replace(',', " "),
        size = px(s.font_size_px),
        fg = full(&s.color_fg),
        line = full(&s.outline_color),
        bold = if s.font_weight >= 600 { -1 } else { 0 },
        italic = if s.italic { -1 } else { 0 },
        spacing = s.letter_spacing * k,
        align = column + row,
        left = (left * w).round(),
        right = (right * w).round(),
        vertical = (EDGE * h).round(),
    )
}

/// When each word is lit: contiguous spans that cover the caption, so the current word stays
/// lit through the pause after it.
fn word_spans(c: &Caption) -> Vec<(i64, i64)> {
    let mut cuts = vec![c.start_ms];
    for w in c.words.iter().skip(1) {
        let last = cuts[cuts.len() - 1];
        cuts.push(w.start_ms.clamp(last, c.end_ms.max(last)));
    }
    cuts.push(c.end_ms);
    cuts.windows(2).map(|p| (p[0], p[1])).collect()
}

/// Generate ASS with the project's style. Burn-in, the preview and the exported file all use
/// this, so they cannot disagree.
pub fn write_ass(p: &Project) -> String {
    let (w, h) = if p.video_width > 0 && p.video_height > 0 {
        (p.video_width, p.video_height)
    } else {
        (1920, 1080)
    };
    let mut out = format!(
        "[Script Info]\nTitle: {title}\nScriptType: v4.00+\nPlayResX: {w}\nPlayResY: {h}\n\
         WrapStyle: 0\nScaledBorderAndShadow: yes\nYCbCr Matrix: TV.709\n\n\
         [V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, \
         OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, \
         Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n\
         {style}\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, \
         Effect, Text\n",
        title = p.name.replace('\n', " "),
        style = ass_style(&p.default_style, w as f32, h as f32),
    );
    for c in &p.captions {
        let speaker = p
            .speakers
            .iter()
            .find(|s| Some(&s.id) == c.speaker_id.as_ref());
        let colour = speaker
            .filter(|_| p.export_config.speaker_colors)
            .and_then(|s| s.color_hex.clone())
            .unwrap_or_else(|| p.default_style.color_fg.clone());
        let name = speaker.map_or(String::new(), |s| {
            s.display_name.replace([',', '\n', '{', '}'], " ")
        });
        let mut event = |a: i64, b: i64, text: String| {
            out.push_str(&format!(
                "Dialogue: 0,{},{},Default,{name},0,0,0,,{{\\c{}}}{text}\n",
                ass_clock(a),
                ass_clock(b),
                inline(&colour),
            ));
        };
        if !p.export_config.highlight_word {
            event(c.start_ms, c.end_ms, ass_text(&c.text()));
            continue;
        }
        // One event per word: the whole caption, with the word being said lit up.
        let lit = if ass_colour(&colour).0 == ass_colour(HIGHLIGHT).0 {
            "#FFFFFF"
        } else {
            HIGHLIGHT
        };
        for (i, (a, b)) in word_spans(c).into_iter().enumerate() {
            if ass_clock(a) == ass_clock(b) {
                continue;
            }
            let words: Vec<String> = c
                .words
                .iter()
                .enumerate()
                .map(|(k, w)| {
                    let t = ass_text(&w.text);
                    if k == i {
                        format!("{{\\c{}}}{t}{{\\c{}}}", inline(lit), inline(&colour))
                    } else {
                        t
                    }
                })
                .collect();
            event(a, b, words.join(" "));
        }
    }
    out
}

// ── Plain text and Word ─────────────────────────────────────────────────────

/// Who speaks, and what they say until someone else speaks or there is a natural break.
fn paragraphs(p: &Project) -> Vec<(Option<&str>, String)> {
    let name = |c: &Caption| {
        p.speakers
            .iter()
            .find(|s| Some(&s.id) == c.speaker_id.as_ref())
            .map(|s| s.display_name.as_str())
    };
    let mut out: Vec<(Option<&str>, String)> = Vec::new();
    let mut last_end = 0;
    for c in &p.captions {
        let who = name(c);
        let go_on = out.last().is_some_and(|(w, t): &(_, String)| {
            let sentence_done = t.ends_with(['.', '!', '?']);
            *w == who && !(sentence_done && (c.start_ms - last_end > 2000 || t.len() > 600))
        });
        if go_on {
            let t = &mut out.last_mut().expect("checked above").1;
            t.push(' ');
            t.push_str(&c.text());
        } else {
            out.push((who, c.text()));
        }
        last_end = c.end_ms;
    }
    out
}

/// Only the words.
pub fn write_txt(p: &Project) -> String {
    let text: Vec<String> = paragraphs(p).into_iter().map(|(_, t)| t).collect();
    text.join("\n\n") + "\n"
}

const DOCX_CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#;
const DOCX_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;

fn run(text: &str, props: &str) -> String {
    let text = text
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(r#"<w:r><w:rPr>{props}</w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

/// The whole text as a Word document, with the name of whoever speaks.
pub fn write_docx(p: &Project) -> AppResult<Vec<u8>> {
    use std::io::Write;
    let para =
        |runs: String| format!(r#"<w:p><w:pPr><w:spacing w:after="160"/></w:pPr>{runs}</w:p>"#);
    let mut body = para(run(&p.name, r#"<w:b/><w:sz w:val="36"/>"#));
    let mut last = None;
    for (who, text) in paragraphs(p) {
        let name = who
            .filter(|_| who != last)
            .map_or(String::new(), |n| run(&format!("{n}: "), "<w:b/>"));
        body.push_str(&para(name + &run(&text, "")));
        last = who;
    }
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}<w:sectPr/></w:body></w:document>"#
    );
    let zip_err = |e: zip::result::ZipError| AppError::Internal(format!("docx zip: {e}"));
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, content) in [
        ("[Content_Types].xml", DOCX_CONTENT_TYPES),
        ("_rels/.rels", DOCX_RELS),
        ("word/document.xml", &document),
    ] {
        z.start_file(name, opt).map_err(zip_err)?;
        z.write_all(content.as_bytes())?;
    }
    Ok(z.finish().map_err(zip_err)?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Speaker, TranslatedLine, Translation};

    fn caption(id: &str, start: i64, end: i64, text: &str) -> Caption {
        let mut words: Vec<Word> = text.split(' ').map(|w| Word::new(w, 0, 1, 90.0)).collect();
        share_time(&mut words, start, end);
        Caption {
            id: id.into(),
            start_ms: start,
            end_ms: end,
            words,
            speaker_id: None,
            style_id: None,
            notes: None,
            ai_generated: true,
            last_edited_at: 0,
        }
    }

    fn project() -> Project {
        let mut p = Project::sample();
        p.captions = vec![
            caption("a", 1500, 3000, "Hei & velkommen <alle>."),
            caption(
                "b",
                3_661_042,
                3_664_000,
                "Jeg møtte en gang en mann på Grorud som sa til meg at det var seint.",
            ),
        ];
        p.speakers = vec![Speaker {
            id: "s".into(),
            display_name: "Berg, Kari".into(),
            color_hex: Some("#7FDDE8".into()),
        }];
        p.captions[1].speaker_id = Some("s".into());
        p
    }

    #[test]
    fn srt_has_numbers_times_and_at_most_two_lines() {
        assert_eq!(
            write_srt(&project()),
            "1\r\n00:00:01,500 --> 00:00:03,000\r\nHei & velkommen <alle>.\r\n\r\n\
             2\r\n01:01:01,042 --> 01:01:04,000\r\nJeg møtte en gang en mann på Grorud\r\n\
             som sa til meg at det var seint.\r\n\r\n"
        );
    }

    #[test]
    fn vtt_is_escaped() {
        let v = write_vtt(&project());
        assert!(v.starts_with("WEBVTT\n\n00:00:01.500 --> 00:00:03.000\n"));
        assert!(v.contains("Hei &amp; velkommen &lt;alle&gt;."));
    }

    #[test]
    fn ass_scales_with_the_picture_and_keeps_fields_intact() {
        let mut p = project();
        p.default_style.font_size_px = 42;
        (p.video_width, p.video_height) = (3840, 2160);
        p.export_config.speaker_colors = true;
        let a = write_ass(&p);
        assert!(a.contains("PlayResY: 2160"));
        assert!(a.contains(",84,"), "twice the size at 4K");
        // A comma in a name would shift every field after it.
        assert!(a.contains("Default,Berg  Kari,0,0,0,,{\\c&HE8DD7F&}Jeg"));
        (p.video_width, p.video_height) = (1080, 1920);
        assert!(write_ass(&p).contains(",42,"));
    }

    #[test]
    fn text_cannot_smuggle_in_ass_commands() {
        let mut p = project();
        p.captions[0].words[0].text = "{\\an8}Hei".into();
        assert!(write_ass(&p).contains("(\u{29F5}an8)Hei"));
    }

    #[test]
    fn highlighting_lights_one_word_at_a_time_without_gaps() {
        let mut p = project();
        p.captions.truncate(1);
        p.export_config.highlight_word = true;
        let a = write_ass(&p);
        let events: Vec<&str> = a.lines().filter(|l| l.starts_with("Dialogue")).collect();
        assert_eq!(events.len(), 4);
        let time = |e: &str, i: usize| e.split(',').nth(i).unwrap().to_string();
        assert_eq!(time(events[0], 1), "0:00:01.50");
        assert_eq!(time(events[3], 2), "0:00:03.00");
        assert!(events.windows(2).all(|w| time(w[0], 2) == time(w[1], 1)));
        assert!(events.iter().all(|e| e.matches("4DD8FF").count() == 1));
    }

    #[test]
    fn word_names_the_speaker_once() {
        let mut p = project();
        p.captions[0].speaker_id = Some("s".into());
        let bytes = write_docx(&p).unwrap();
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut xml = String::new();
        std::io::Read::read_to_string(&mut z.by_name("word/document.xml").unwrap(), &mut xml)
            .unwrap();
        assert_eq!(xml.matches("Berg, Kari: ").count(), 1);
        assert!(xml.contains("Hei &amp; velkommen &lt;alle&gt;."));
        assert!(write_txt(&p).starts_with("Hei & velkommen <alle>.\n\nJeg møtte"));
    }

    #[test]
    fn a_translation_keeps_the_timing() {
        let mut p = project();
        assert!(translated(&p, "en").is_err());
        p.translations = vec![Translation {
            language: "en".into(),
            lines: vec![TranslatedLine {
                caption_id: "a".into(),
                source: "x".into(),
                text: "Hello and welcome, all of you.".into(),
            }],
        }];
        let e = translated(&p, "en").unwrap();
        assert_eq!(e.captions.len(), 1);
        assert_eq!(e.captions[0].text(), "Hello and welcome, all of you.");
        assert_eq!((e.captions[0].start_ms, e.captions[0].end_ms), (1500, 3000));
        e.validate().unwrap();
    }
}
