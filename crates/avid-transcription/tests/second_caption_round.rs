use avid_transcription::*;
use std::{hint::black_box, time::Instant};

fn transcript(language: &str, tokens: &[&str], repetitions: usize) -> Transcript {
    Transcript {
        segments: vec![Segment {
            text: tokens.concat(),
            words: tokens
                .iter()
                .cycle()
                .take(tokens.len() * repetitions)
                .enumerate()
                .map(|(index, &token)| Word {
                    text: token.into(),
                    start_seconds: Some(index as f64 / 10.0),
                    end_seconds: Some(index as f64 / 10.0 + 0.09),
                    confidence: None,
                    timing_method: None,
                })
                .collect(),
            start_seconds: None,
            end_seconds: None,
        }],
        language: Some(language.into()),
        provenance: Provenance::new("caption-test", "fixture"),
        alignment_provenance: None,
    }
}

#[test]
fn offset_cannot_make_invalid_source_timing_valid() {
    let mut source = transcript("en", &["bad", "start"], 1);
    source.segments[0].words[0].start_seconds = Some(-0.1);
    assert!(source.validate().is_err());
    assert!(source.offsetting(1.0).is_err());
}

#[test]
fn character_budget_preserves_spaces_punctuation_and_unspaced_scripts() {
    let options = CaptionOptions {
        maximum_characters: 5,
        ..Default::default()
    };
    for (language, tokens, expected) in [
        (
            "en",
            &[" \tHi", ", ", "a", "b", "é!"][..],
            &["Hi, a", "b é!"][..],
        ),
        (
            "zh-Hans",
            &[" 中 ", "文", "标", "！", "新"][..],
            &["中 文标！", "新"][..],
        ),
        (
            "en",
            &["你好", "世", "界", "é", "x"][..],
            &["你好世界é", "x"][..],
        ),
    ] {
        let source = transcript(language, tokens, 1);
        let cues = caption_cues(&source, &options, &Default::default()).unwrap();
        assert_eq!(
            cues.iter().map(|cue| cue.text.as_str()).collect::<Vec<_>>(),
            expected
        );
        assert_eq!(
            cues.iter().map(|cue| cue.words.len()).sum::<usize>(),
            tokens.len()
        );
    }
}

#[test]
fn thai_captions_use_the_same_spacing_for_apple_and_bcp47_locale_identifiers() {
    for locale in ["th_TH", "th-TH", "TH_th", "th@calendar=buddhist"] {
        let source = transcript(locale, &["สวัสดี", "ครับ"], 1);
        let cues = caption_cues(&source, &Default::default(), &Default::default()).unwrap();
        assert_eq!(cues.len(), 1, "{locale}");
        assert_eq!(cues[0].text, "สวัสดีครับ", "{locale}");
    }
}

#[test]
fn caption_timing_requires_visible_words_regardless_of_segment_text() {
    let mut source = transcript("en", &["Ready.", " "], 1);
    let whitespace = &mut source.segments[0].words[1];
    whitespace.start_seconds = None;
    whitespace.end_seconds = None;
    assert!(source.has_complete_word_timing());
    let cues = caption_cues(&source, &Default::default(), &Default::default()).unwrap();
    assert_eq!(cues[0].text, "Ready.");
    assert_eq!(cues[0].words.len(), 1);

    let segment = &mut source.segments[0];
    segment.text.clear();
    segment.words[0].start_seconds = None;
    segment.words[0].end_seconds = None;
    assert!(!source.has_complete_word_timing());
    assert!(matches!(
        caption_cues(&source, &Default::default(), &Default::default()),
        Err(Error::MissingWordTiming)
    ));

    let segment = &mut source.segments[0];
    segment.text = "Unaligned".into();
    segment.words.remove(0);
    assert!(!source.has_complete_word_timing());
}

#[test]
fn caption_export_flattens_bare_carriage_returns_and_preserves_escaping() {
    let cue = CaptionCue {
        start_seconds: 0.0,
        end_seconds: 1.0,
        text: "First\rsecond\r\nthird & <fourth>".into(),
        words: Vec::new(),
    };
    for web_vtt in [false, true] {
        let output = export_captions(std::slice::from_ref(&cue), web_vtt).unwrap();
        assert!(!output.contains('\r'));
        assert!(output.contains("\nFirst second third &amp; &lt;fourth&gt;\n\n"));
    }
}

#[test]
#[ignore = "diagnostic comparison; run with --release --ignored --nocapture"]
fn caption_grouping_benchmark() {
    for (language, tokens, repetitions, options) in [
        (
            "en",
            &[" Breaking", "news,", "with", "é", "and", "numbers."][..],
            1000,
            CaptionOptions::default(),
        ),
        (
            "en",
            &[" Long", "text,", "and", "mix", "你好", "é !"][..],
            1000,
            CaptionOptions {
                maximum_characters: 512,
                maximum_words: 128,
                maximum_duration: 60.0,
                maximum_pause: 1.0,
            },
        ),
        (
            "zh-Hans",
            &["中", "文", "测", "试", "空 白", "。"][..],
            1000,
            CaptionOptions::default(),
        ),
    ] {
        let source = transcript(language, tokens, repetitions);
        let window = CaptionWindow::default();
        let captions = caption_cues(&source, &options, &window).unwrap();
        let serialized = serde_json::to_vec(&captions).unwrap();
        use sha2::{Digest, Sha256};
        let mut samples = Vec::new();
        for _ in 0..17 {
            let start = Instant::now();
            for _ in 0..8 {
                black_box(caption_cues(black_box(&source), black_box(&options), &window).unwrap());
            }
            samples.push(start.elapsed().as_secs_f64() * 1000.0 / 8.0);
        }
        samples.sort_by(f64::total_cmp);
        println!(
            "{language}/{} median_ms={:.5} cues={} sha256={}",
            options.maximum_characters,
            samples[8],
            captions.len(),
            Sha256::digest(serialized)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        );
    }
}
