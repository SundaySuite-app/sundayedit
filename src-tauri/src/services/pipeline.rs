//! From a recording to a text with questions: sound → first listener → second listener →
//! voices → doubt → questions.
//!
//! Each step leaves its result in the recording's work folder. A run that is cut off — paused,
//! power gone, app closed — goes on from the last finished piece.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crate::error::{AppError, AppResult};
use crate::model::{ExportConfig, Project, Style, Word};
use crate::services::asr::captionize::captionize;
#[cfg(feature = "whisper")]
use crate::services::asr::chunks::Heard;
use crate::services::asr::chunks::tidy_times;
use crate::services::asr::packs::ModelPack;
use crate::services::diarize::{SpeakerTurn, assign_speakers};
#[cfg(feature = "whisper")]
use crate::services::doubt::join;
use crate::services::doubt::text::{Lang, compare, tokens};
use crate::services::doubt::{HeardWord, gaps, signals, signals::AnswerSource};
use crate::services::library::{Recording, Step};
use crate::services::wordlists::{self, Term};
use crate::services::{questions, video, waveform};

/// When the two listeners disagree about more than this share of the words, the recording is
/// most likely in another language than the user chose.
const WRONG_LANGUAGE: f32 = 0.6;
/// Both listeners take this many pieces first, about a minute, so a wrong language is found
/// before the user has waited for the whole recording.
#[cfg_attr(not(onnx), allow(dead_code))]
const TASTE: usize = 2;
/// Fewer words than this say nothing about the language. The whole recording is checked too.
#[cfg_attr(not(onnx), allow(dead_code))]
const TASTE_WORDS: usize = 40;

pub struct Job {
    pub recording: Recording,
    pub terms: Vec<Term>,
    /// The user's saved look, for new recordings.
    pub style: Option<(Style, ExportConfig)>,
    pub models: PathBuf,
    pub work: PathBuf,
    pub cancel: Arc<AtomicBool>,
}

pub enum Update {
    /// Where it is, 0..1 within the step.
    Progress(Step, f32),
    /// The text so far.
    Text(String),
}

pub struct Done {
    pub project: Project,
    /// Confirmed terms that turned up in this recording.
    pub used_terms: HashSet<String>,
}

pub fn audio_path(work: &Path) -> PathBuf {
    work.join("audio.wav")
}
pub fn loudness_path(work: &Path) -> PathBuf {
    work.join("loudness.bin")
}
/// Present when the user has said the language is right after all.
pub fn language_confirmed_path(work: &Path) -> PathBuf {
    work.join("language-confirmed")
}

/// Forget what was heard, so the recording is listened to again. The sound itself is kept.
pub fn forget(work: &Path) {
    for f in [
        "first.json",
        "second.json",
        "turns.json",
        "language-confirmed",
    ] {
        let _ = std::fs::remove_file(work.join(f));
    }
}

#[cfg(feature = "whisper")]
fn store<T: serde::Serialize>(path: &Path, value: &T) -> AppResult<()> {
    let part = path.with_extension("part");
    std::fs::write(&part, serde_json::to_vec(value)?)?;
    std::fs::rename(part, path)?;
    Ok(())
}

#[cfg(feature = "whisper")]
fn stored<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

/// Names and terms worth listening for: the word list, and names in what the user wrote.
fn expected(job: &Job) -> Vec<String> {
    let mut out: Vec<String> = job.terms.iter().map(|t| t.term.clone()).collect();
    for n in wordlists::names_in(&job.recording.settings.topic) {
        if !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

/// Listen to the recording and build its project. Blocking; run it off the UI thread.
pub fn run(job: &Job, on: &dyn Fn(Update)) -> AppResult<Done> {
    let r = &job.recording;
    let language = r.settings.language.as_str();
    if !ModelPack::for_language(language).is_installed(&job.models) {
        return Err(AppError::ModelsMissing);
    }
    std::fs::create_dir_all(&job.work)?;

    on(Update::Progress(Step::Prepare, 0.0));
    let source = Path::new(&r.source_path);
    let meta = video::probe(source)?;
    let audio = audio_path(&job.work);
    waveform::ensure_audio(source, &audio)?;
    waveform::ensure_loudness(&audio, &loudness_path(&job.work))?;
    let pcm = waveform::read_samples(&audio)?;

    let (first, second, turns) = listen(job, &pcm, on)?;

    on(Update::Progress(Step::Questions, 0.0));
    if first.is_empty() {
        return Err(AppError::NoSpeech);
    }
    check_language(job, &first, &second)?;
    let now = chrono::Utc::now().timestamp_millis();
    let (style, export_config) = job.style.clone().unwrap_or_default();
    let mut project = Project {
        id: r.id.clone(),
        name: r.name.clone(),
        video_path: r.source_path.clone(),
        video_content_hash: video::content_hash(source)?,
        video_duration_ms: meta.duration_ms,
        video_width: meta.width,
        video_height: meta.height,
        video_fps: meta.fps,
        audio_wav_path: Some(audio.to_string_lossy().into_owned()),
        language: r.settings.language.clone(),
        default_style: style,
        context_description: Some(r.settings.topic.clone()).filter(|t| !t.trim().is_empty()),
        captions: vec![],
        speakers: vec![],
        export_config,
        questions: vec![],
        translations: vec![],
        word_list_id: r.settings.word_list_id.clone(),
        created_at: now,
        updated_at: now,
    };
    let used_terms = fill(
        &mut project,
        first,
        &second,
        &turns,
        &job.terms,
        &expected(job),
    )?;
    Ok(Done {
        project,
        used_terms,
    })
}

fn check_language(job: &Job, first: &[HeardWord], second: &[HeardWord]) -> AppResult<()> {
    let language = &job.recording.settings.language;
    if !second.is_empty()
        && !language_confirmed_path(&job.work).exists()
        && disagreement(first, second, language) > WRONG_LANGUAGE
    {
        return Err(AppError::WrongLanguage);
    }
    Ok(())
}

type Listened = (Vec<HeardWord>, Vec<HeardWord>, Vec<SpeakerTurn>);

#[cfg(feature = "whisper")]
fn listen(job: &Job, pcm: &[f32], on: &dyn Fn(Update)) -> AppResult<Listened> {
    use crate::services::asr::{AsrOptions, first, packs};
    let s = &job.recording.settings;
    let file = job.work.join("first.json");
    let failed = std::cell::RefCell::new(None);
    let keep = |file: &Path, step, f, heard: &Heard| {
        if let Err(e) = store(file, heard) {
            // Listening goes on; only the safety net is gone.
            failed.borrow_mut().get_or_insert(e);
        }
        on(Update::Progress(step, f));
    };
    let opts = AsrOptions {
        language: s.language.clone(),
        priming_terms: expected(job),
        context_description: Some(s.topic.clone()),
        ..Default::default()
    };
    let listen_first = |pieces| {
        first::listen(
            &packs::whisper_model(&job.models, &s.language),
            pcm,
            &opts,
            stored(&file).unwrap_or_default(),
            pieces,
            &|f, heard| {
                keep(&file, Step::First, f, heard);
                on(Update::Text(join(&heard.words)));
            },
            &job.cancel,
        )
    };
    on(Update::Progress(Step::First, 0.0));
    #[cfg(onnx)]
    if stored::<Heard>(&file).is_none_or(|h| h.pieces < TASTE) {
        let first = listen_first(Some(TASTE))?;
        if first.len() >= TASTE_WORDS {
            // Counted as part of the first listening: to the user this is one step.
            let quiet = |file: &Path, _, _, heard: &Heard| {
                keep(file, Step::First, 0.0, heard);
            };
            check_language(job, &first, &listen_again(job, pcm, &quiet, Some(TASTE))?)?;
        }
    }
    let first = listen_first(None)?;
    on(Update::Text(join(&first)));
    let (second, turns) = check(job, pcm, on, &keep)?;
    if let Some(e) = failed.into_inner() {
        tracing::warn!("could not save progress: {e}");
    }
    Ok((first, second, turns))
}

#[cfg(feature = "whisper")]
type Keep<'a> = &'a dyn Fn(&Path, Step, f32, &Heard);

#[cfg(onnx)]
fn listen_again(
    job: &Job,
    pcm: &[f32],
    keep: Keep,
    pieces: Option<usize>,
) -> AppResult<Vec<HeardWord>> {
    use crate::services::asr::{packs, second::SecondListener};
    let s = &job.recording.settings;
    let m = &job.models;
    let file = job.work.join("second.json");
    let mut listener = if s.language == "en" {
        SecondListener::parakeet(&packs::mel_model(m), &packs::parakeet_dir(m))?
    } else {
        SecondListener::pianissimo(
            &packs::pianissimo_dir(m),
            s.language == "nn",
            &expected(job),
        )?
    };
    listener.listen(
        pcm,
        stored(&file).unwrap_or_default(),
        pieces,
        &|f, heard| keep(&file, Step::Second, f, heard),
        &job.cancel,
    )
}

/// The second listener and the voices.
#[cfg(onnx)]
fn check(
    job: &Job,
    pcm: &[f32],
    on: &dyn Fn(Update),
    keep: Keep,
) -> AppResult<(Vec<HeardWord>, Vec<SpeakerTurn>)> {
    use crate::services::asr::packs;
    let s = &job.recording.settings;
    let m = &job.models;
    on(Update::Progress(Step::Second, 0.0));
    let second = listen_again(job, pcm, keep, None)?;
    if !s.split_speakers || !ModelPack::Speakers.is_installed(m) {
        return Ok((second, vec![]));
    }
    on(Update::Progress(Step::Speakers, 0.0));
    let file = job.work.join("turns.json");
    let turns = match stored(&file) {
        Some(t) => t,
        None => {
            let t = crate::services::voices::find_turns(
                &packs::segmentation_model(m),
                &packs::voice_model(m),
                pcm,
                None,
                &|f| on(Update::Progress(Step::Speakers, f)),
                &job.cancel,
            )?;
            store(&file, &t)?;
            t
        }
    };
    Ok((second, turns))
}

/// Intel Macs have no second listener: questions come from low confidence and the word list.
#[cfg(all(feature = "whisper", not(onnx)))]
fn check(
    _: &Job,
    _: &[f32],
    _: &dyn Fn(Update),
    _: Keep,
) -> AppResult<(Vec<HeardWord>, Vec<SpeakerTurn>)> {
    Ok((vec![], vec![]))
}

#[cfg(not(feature = "whisper"))]
fn listen(_: &Job, _: &[f32], _: &dyn Fn(Update)) -> AppResult<Listened> {
    Err(AppError::Internal(
        "this build cannot listen; build with --features whisper".into(),
    ))
}

/// Share of the words the two listeners disagree about.
fn disagreement(a: &[HeardWord], b: &[HeardWord], language: &str) -> f32 {
    let lang = Lang::from_code(language);
    let t = |w: &[HeardWord]| tokens(w.iter().map(|w| w.text.as_str()), lang);
    let (a, b) = (t(a), t(b));
    compare(&a, &b).errors() as f32 / a.len().max(b.len()).max(1) as f32
}

/// Turn what was heard into captions, speakers and questions. Returns the confirmed terms found.
fn fill(
    project: &mut Project,
    mut first: Vec<HeardWord>,
    second: &[HeardWord],
    turns: &[SpeakerTurn],
    terms: &[Term],
    expected: &[String],
) -> AppResult<HashSet<String>> {
    let new_id = || uuid::Uuid::now_v7().to_string();
    tidy_times(&mut first);
    let mut second = second.to_vec();
    let fixed = wordlists::correct(&mut first, terms);
    wordlists::correct(&mut second, terms);
    tidy_times(&mut first);

    // Sentences the first listener skipped are put in from the second, and marked.
    let lang = Lang::from_code(&project.language);
    let filled = gaps::fill(&first, &second, lang);
    let settled: HashSet<usize> = fixed.settled.iter().map(|&i| filled.now(i)).collect();
    let first = filled.words;
    // With one listener there is nothing to compare with.
    let other = if second.is_empty() { &first } else { &second };
    let mut doubts = signals::find_filled(&first, &filled.places, other, expected, lang);
    doubts.retain(|d| d.from == d.to || !(d.from..d.to).all(|i| settled.contains(&i)));

    let now = project.created_at;
    let words = first
        .iter()
        .map(|w| {
            Word::new(
                w.text.clone(),
                w.start_ms,
                w.end_ms,
                w.p.clamp(0.0, 1.0) * 100.0,
            )
        })
        .collect();
    project.captions = captionize(words, turns, project.video_duration_ms, now, new_id);
    questions::attach(project, &signals::group(doubts), new_id);
    if !turns.is_empty() {
        *project = assign_speakers(project, turns, now);
        let names: Vec<String> = expected
            .iter()
            .filter(|n| wordlists::names_in(n).len() == 1)
            .cloned()
            .collect();
        questions::ask_speakers(project, &names, new_id);
    } else {
        project
            .questions
            .sort_by(|a, b| b.score.total_cmp(&a.score));
    }
    // The rules know only «expected». The user is told where a suggestion really comes from.
    for o in project.questions.iter_mut().flat_map(|q| &mut q.options) {
        if o.source == AnswerSource::WordList && !terms.iter().any(|t| t.term == o.text) {
            o.source = AnswerSource::Topic;
        }
    }
    project.validate().map_err(AppError::Invariant)?;
    Ok(fixed.terms)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::QuestionStatus;

    fn heard(s: &str) -> Vec<HeardWord> {
        s.split(' ')
            .enumerate()
            .map(|(i, w)| HeardWord::new(w, i as i64 * 400, i as i64 * 400 + 390, 0.95))
            .collect()
    }

    fn text(p: &Project) -> String {
        p.captions
            .iter()
            .map(|c| c.text())
            .collect::<Vec<_>>()
            .join(" ")
    }

    const FIRST: &str = "Vi samlet inn 40 000 kroner i fjor. Så ringte Torebakke, og han \
                         snakket om kerigma og nåde hele kvelden uten å stoppe.";
    const SECOND: &str = "Vi samlet inn 14 000 kroner i fjor. Så ringte Tore Bakke, og han \
                          snakket om kerygma og nåde hele kvelden uten å stoppe.";

    /// The product's one unbreakable rule. The exception is the test after this one.
    #[test]
    fn no_word_changes_until_the_user_answers() {
        let mut p = Project::sample();
        fill(
            &mut p,
            heard(FIRST),
            &heard(SECOND),
            &[],
            &[],
            &["kerygma".into()],
        )
        .unwrap();
        assert!(!p.questions.is_empty());
        assert_eq!(text(&p), FIRST);
        for q in p.questions.clone() {
            p = questions::skip(&p, &q.id, 1).unwrap();
        }
        assert_eq!(text(&p), FIRST);

        let q = p.questions.iter().find(|q| q.text == "kerigma").unwrap();
        let answered = questions::answer(&p, &q.id.clone(), "kerygma", 1).unwrap();
        assert_eq!(text(&answered), FIRST.replace("kerigma", "kerygma"));
    }

    /// A sentence the first listener skipped is put in, marked, and taken out in one answer.
    #[test]
    fn a_skipped_sentence_is_in_the_text_and_marked() {
        let said = "Vi samlet inn 40 000 kroner i fjor. Det var mer enn noen hadde trodd på \
                    forhånd, sa kassereren. Så ringte presten og takket.";
        let first = "Vi samlet inn 40 000 kroner i fjor. Så ringte presten og takket.";
        let mut p = Project::sample();
        fill(&mut p, heard(first), &heard(said), &[], &[], &[]).unwrap();
        assert_eq!(text(&p), said);

        let q: Vec<_> = p.questions.iter().collect();
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].kind, crate::model::QuestionKind::Filled);
        assert!(!q[0].asked);
        let marked: Vec<&str> = p
            .captions
            .iter()
            .flat_map(|c| &c.words)
            .filter(|w| w.place_id.is_some())
            .map(|w| w.text.as_str())
            .collect();
        assert_eq!(
            marked.join(" "),
            "Det var mer enn noen hadde trodd på forhånd, sa kassereren."
        );

        let id = q[0].id.clone();
        let kept = questions::answer(&p, &id, &q[0].text.clone(), 1).unwrap();
        assert_eq!(text(&kept), said);
        assert!(
            kept.captions
                .iter()
                .flat_map(|c| &c.words)
                .all(|w| w.place_id.is_none())
        );
        let out = questions::answer(&p, &id, "", 1).unwrap();
        assert_eq!(text(&out), first);
    }

    #[test]
    fn a_confirmed_word_is_corrected_and_never_asked_about() {
        let mut p = Project::sample();
        let term = Term {
            id: "t".into(),
            term: "Tore Bakke".into(),
            aliases: vec!["Torebakke".into()],
            confirmed: true,
            used: 0,
        };
        let used = fill(
            &mut p,
            heard(FIRST),
            &heard(SECOND),
            &[],
            &[term],
            &["Tore Bakke".into()],
        )
        .unwrap();
        assert!(text(&p).contains("ringte Tore Bakke, og"));
        assert!(!p.questions.iter().any(|q| q.text.contains("Bakke")));
        assert!(used.contains("Tore Bakke"));
    }

    #[test]
    fn speakers_are_asked_about_with_names_from_the_topic() {
        let mut p = Project::sample();
        let turns = [SpeakerTurn {
            start_ms: 0,
            end_ms: 60_000,
            speaker: "0".into(),
        }];
        let long = [FIRST; 4].join(" ");
        fill(
            &mut p,
            heard(&long),
            &heard(&long),
            &turns,
            &[],
            &["Ingrid Solheim".into(), "kerygma".into()],
        )
        .unwrap();
        let q = &p.questions[0];
        assert!(q.speaker_id.is_some() && q.status == QuestionStatus::Open);
        assert_eq!(q.options.len(), 1);
        assert_eq!(q.options[0].text, "Ingrid Solheim");
        assert_eq!(q.options[0].source, AnswerSource::Topic);
    }

    #[test]
    fn a_wrong_language_shows_as_total_disagreement() {
        let a = heard("dette er ikke det samme som han sa i går");
        assert!(
            disagreement(
                &a,
                &heard("this is nothing like what she heard there"),
                "no"
            ) > 0.6
        );
        assert!(disagreement(&heard(FIRST), &heard(SECOND), "no") < 0.3);
    }
}
