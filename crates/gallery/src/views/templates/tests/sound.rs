//! What the engine makes, sample by sample.

use std::time::{Duration, Instant};

use totemui::EnvelopeShape;

use crate::views::templates::synth::audio::{Audio, WINDOW};
use crate::views::templates::synth::dsp::{Command, Engine, Note, Tuning, Wave, frequency};

const RATE: f64 = 48_000.0;

const OPEN: Tuning = Tuning {
    cutoff: 20_000.0,
    resonance: 0.0,
    volume: 20.0,
};

/// On at once, and off at once.
const ORGAN: EnvelopeShape = EnvelopeShape {
    attack: 0.0,
    decay: 0.0,
    sustain: 1.0,
    release: 0.0,
};

fn note(id: u64, pitch: u8, wave: Wave) -> Note {
    Note {
        id,
        pitch,
        velocity: 0.8,
        wave,
        envelope: ORGAN,
        at: 0.0,
    }
}

fn engine(tuning: Tuning, notes: &[Note]) -> Engine {
    let mut engine = Engine::new(RATE, tuning);
    for note in notes {
        engine.apply(Command::Start(*note));
    }
    engine
}

fn run(engine: &mut Engine, seconds: f64) -> Vec<f32> {
    let count = (seconds * RATE).round() as usize;
    (0..count).map(|_| engine.sample()).collect()
}

fn peak(samples: &[f32]) -> f32 {
    samples
        .iter()
        .fold(0.0, |peak, sample| peak.max(sample.abs()))
}

fn power(samples: &[f32]) -> f64 {
    let sum: f64 = samples
        .iter()
        .map(|sample| f64::from(*sample).powi(2))
        .sum();
    (sum / samples.len() as f64).sqrt()
}

/// How much of one frequency there is.
fn strength(samples: &[f32], frequency: f64) -> f64 {
    let (mut real, mut imaginary) = (0.0, 0.0);
    for (index, sample) in samples.iter().enumerate() {
        let turn = std::f64::consts::TAU * frequency * index as f64 / RATE;
        real += f64::from(*sample) * turn.cos();
        imaginary += f64::from(*sample) * turn.sin();
    }
    2.0 * real.hypot(imaginary) / samples.len() as f64
}

/// The sound of one note after it has settled.
fn settled(tuning: Tuning, pitch: u8, wave: Wave) -> Vec<f32> {
    let mut engine = engine(tuning, &[note(1, pitch, wave)]);
    run(&mut engine, 1.0);
    run(&mut engine, 1.0)
}

#[test]
fn notes_are_tuned_to_a() {
    assert_eq!(frequency(69), 440.0);
    assert_eq!(frequency(57), 220.0);
    assert!((frequency(60) - 261.6256).abs() < 1e-3);
}

#[test]
fn nothing_played_is_silence() {
    let mut engine = engine(OPEN, &[]);
    assert_eq!(peak(&run(&mut engine, 0.1)), 0.0);
    assert!((engine.time() - 0.1).abs() < 1e-9);
}

#[test]
fn each_wave_has_its_own_overtones() {
    // The strength of the second and third overtone next to the first, as in a Fourier series.
    let waves = [
        (Wave::Sine, 0.0, 0.0),
        (Wave::Triangle, 0.0, 1.0 / 9.0),
        (Wave::Sawtooth, 1.0 / 2.0, 1.0 / 3.0),
        (Wave::Square, 0.0, 1.0 / 3.0),
    ];
    for (wave, second, third) in waves {
        let sound = settled(OPEN, 57, wave);
        let base = strength(&sound, 220.0);
        assert!(base > 0.01, "{wave:?}");
        for (overtone, wanted) in [(440.0, second), (660.0, third)] {
            let share = strength(&sound, overtone) / base;
            assert!(
                (share - wanted).abs() < 0.02,
                "{wave:?} at {overtone}: {share}"
            );
        }
    }
}

#[test]
fn high_notes_do_not_alias() {
    // 4186 Hz. The sixth overtone would be at 25116 Hz, and fold back to 22884 Hz.
    let sound = settled(OPEN, 108, Wave::Sawtooth);
    let base = strength(&sound, frequency(108));
    let folded = strength(&sound, RATE - 6.0 * frequency(108));
    assert!(folded < base / 20.0, "{folded} of {base}");
}

#[test]
fn the_filter_takes_the_highs_and_resonates() {
    let at = |cutoff, resonance| Tuning {
        cutoff,
        resonance,
        ..OPEN
    };
    let loud = |tuning, pitch| power(&settled(tuning, pitch, Wave::Sine));
    // Two octaves above the cutoff, a second order filter takes about 24 dB.
    let taken = 20.0 * (loud(at(440.0, 0.0), 93) / loud(OPEN, 93)).log10();
    assert!((-27.0..-19.0).contains(&taken), "{taken}");
    // Far below it, nothing.
    let kept = loud(at(4000.0, 0.0), 45) / loud(OPEN, 45);
    assert!((kept - 1.0).abs() < 0.02, "{kept}");
    // Resonance is in decibels at the cutoff: 50 of 100 are 10 dB.
    let raised = 20.0 * (loud(at(440.0, 50.0), 69) / loud(at(440.0, 0.0), 69)).log10();
    assert!((6.0..10.5).contains(&raised), "{raised}");
}

#[test]
fn the_envelope_rises_falls_and_fades() {
    let envelope = EnvelopeShape {
        attack: 0.1,
        decay: 0.3,
        sustain: 0.5,
        release: 0.4,
    };
    // Quiet enough to pass the compressor as it is.
    let quiet = Tuning {
        volume: 10.0,
        ..OPEN
    };
    let sine = Note {
        envelope,
        ..note(1, 81, Wave::Sine)
    };
    let mut engine = engine(quiet, &[sine]);
    let half = peak(&run(&mut engine, 0.056)[2400..]);
    let top = peak(&run(&mut engine, 0.07));
    let held = {
        run(&mut engine, 0.9);
        peak(&run(&mut engine, 0.01))
    };
    assert!((half / top - 0.5).abs() < 0.08, "{half} of {top}");
    assert!((held / top - 0.5).abs() < 0.03, "{held} of {top}");

    let now = engine.time();
    engine.apply(Command::End(1, now));
    // The release falls by e every quarter of its time.
    run(&mut engine, 0.1);
    let fading = peak(&run(&mut engine, 0.01));
    assert!((0.3..0.45).contains(&(fading / held)), "{}", fading / held);
    run(&mut engine, 0.6);
    assert!(peak(&run(&mut engine, 0.1)) < 1e-4);
}

#[test]
fn a_note_waits_for_its_time() {
    let later = Note {
        at: 0.5,
        ..note(1, 69, Wave::Square)
    };
    let mut engine = engine(OPEN, &[later]);
    assert_eq!(peak(&run(&mut engine, 0.5)), 0.0);
    assert!(peak(&run(&mut engine, 0.05)) > 0.01);
}

#[test]
fn an_end_belongs_to_one_note() {
    let mut engine = engine(OPEN, &[note(1, 57, Wave::Sine), note(2, 69, Wave::Sine)]);
    engine.apply(Command::End(1, 0.1));
    // Nobody has this id, so nothing happens.
    engine.apply(Command::End(9, 0.0));
    run(&mut engine, 1.0);
    let sound = run(&mut engine, 1.0);
    assert!(strength(&sound, 220.0) < 1e-4);
    assert!(strength(&sound, 440.0) > 0.01);
}

#[test]
fn knobs_glide() {
    let sine = [note(1, 45, Wave::Sine)];
    let step = |samples: &[f32]| {
        let steps = samples.windows(2).map(|pair| (pair[1] - pair[0]).abs());
        steps.fold(0.0, f32::max)
    };
    let mut engine = engine(OPEN, &sine);
    run(&mut engine, 1.0);
    let before = step(&run(&mut engine, 0.1));
    engine.apply(Command::Tune(Tuning {
        volume: 0.0,
        ..OPEN
    }));
    let during = step(&run(&mut engine, 0.1));
    assert!(during < before * 1.5, "{during} after {before}");
    run(&mut engine, 0.5);
    assert!(peak(&run(&mut engine, 0.1)) < 1e-5);
}

#[test]
fn too_many_notes_do_not_fail() {
    let loud = Tuning {
        cutoff: 8000.0,
        resonance: 100.0,
        volume: 100.0,
    };
    // More than there are voices.
    let notes: Vec<Note> = (0..200)
        .map(|id| note(id, 30 + (id % 60) as u8, Wave::Square))
        .collect();
    let mut engine = engine(loud, &notes);
    let sound = run(&mut engine, 1.0);
    assert!(sound.iter().all(|sample| sample.is_finite()));
}

#[test]
fn the_newest_note_gets_a_voice() {
    let mut notes: Vec<Note> = (0..64).map(|id| note(id, 40, Wave::Sine)).collect();
    notes.push(note(64, 93, Wave::Sine));
    let mut engine = engine(OPEN, &notes);
    run(&mut engine, 0.5);
    assert!(strength(&run(&mut engine, 1.0), frequency(93)) > 1e-3);
}

#[test]
fn silence_keeps_time() {
    let start = Instant::now();
    let mut audio = Audio::open(OPEN, start);
    assert!(!audio.is_lost());
    assert_eq!(audio.samples(), vec![0.0; WINDOW]);
    audio.send(Command::Start(note(1, 69, Wave::Sine)));
    let later = |ms| start + Duration::from_millis(ms);
    assert!((audio.time(later(100)) - 0.1).abs() < 1e-3);
    assert!(peak(&audio.samples()) > 0.01);
    // After a sleep it catches up on a little, and goes on from there.
    let woken = audio.time(later(60_100));
    assert!(woken < 0.5, "{woken}");
    assert!((audio.time(later(60_200)) - woken - 0.1).abs() < 1e-3);
}
/// The power and the peak of what the same graph makes in Chromium, in an `OfflineAudioContext`.
#[test]
fn it_sounds_like_web_audio() {
    let chord: &[u8] = &[60, 63, 67, 72];
    let browser = [
        (&chord[..1], 20.0, 0.0307, 0.0888),
        (&chord[..1], 60.0, 0.2008, 0.5817),
        (chord, 60.0, 0.2848, 1.0262),
        (chord, 100.0, 0.3720, 1.4382),
    ];
    for (pitches, volume, loud, top) in browser {
        let notes = pitches
            .iter()
            .map(|pitch| note(u64::from(*pitch), *pitch, Wave::Sawtooth));
        let tuning = Tuning {
            cutoff: 2400.0,
            resonance: 30.0,
            volume,
        };
        let mut engine = engine(tuning, &notes.collect::<Vec<_>>());
        run(&mut engine, 0.5);
        let sound = run(&mut engine, 0.5);
        let (power, peak) = (power(&sound), f64::from(peak(&sound)));
        assert!((power / loud - 1.0).abs() < 0.03, "{power} for {loud}");
        assert!((peak / top - 1.0).abs() < 0.1, "{peak} for {top}");
    }
}
