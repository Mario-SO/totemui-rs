//! The simulations, without a window.

use std::time::{Duration, UNIX_EPOCH};

use totemui::{ChatRun, Face, StepPattern};

use crate::views::templates::agent::{Job, PLAN, Phase, Turn, answer};
use crate::views::templates::launch::{Flight, altitude, clock_text, propellant, speed};
use crate::views::templates::monitor::{Fleet, Health, time_of_day};
use crate::views::templates::synth::{STEPS, Sequencer, loudness, steady};

#[test]
fn a_fleet_moves_on_and_restarts() {
    let mut fleet = Fleet::new();
    let second = fleet.services[0].load[1];
    assert!(fleet.advance().is_empty());
    let service = &mut fleet.services[0];
    assert_eq!(service.load[0], second);
    assert_eq!(service.load.len(), 60);
    assert_eq!(service.latency.len(), 60);

    service.down = 2;
    assert_eq!(service.health(0.0), Health::Restarting);
    assert!(fleet.advance().is_empty());
    assert_eq!(fleet.services[0].latest(), 0.0);
    assert_eq!(fleet.advance(), ["GATEWAY"]);
    fleet.advance();
    let service = &fleet.services[0];
    assert!(service.latest() > 0.0);
    assert_eq!(service.health(100.0), Health::Healthy);
    assert_eq!(service.health(1.0), Health::OverLimit);
}

#[test]
fn a_fleet_stays_within_its_scales() {
    let mut fleet = Fleet::new();
    for _ in 0..300 {
        fleet.advance();
        for service in &fleet.services {
            assert!((0.0..=99.0).contains(&service.latest()), "{}", service.name);
        }
    }
}

#[test]
fn the_time_of_day_starts_over_at_midnight() {
    let at = |seconds| time_of_day(UNIX_EPOCH + Duration::from_secs(seconds));
    assert_eq!(at(0), "00:00:00");
    assert_eq!(at(86_400 * 3 + 13 * 3600 + 2 * 60 + 9), "13:02:09");
    assert_eq!(at(86_399), "23:59:59");
}

#[test]
fn a_flight_reports_each_event_once() {
    let mut flight = Flight::new();
    let mut calls = Vec::new();
    while !flight.is_finished() {
        calls.extend(flight.advance(0.3).map(|call| call.text));
    }
    assert_eq!(calls.len(), 8);
    assert_eq!(calls.first(), Some(&"INTERNAL POWER"));
    assert_eq!(calls.last(), Some(&"ORBIT"));
    assert_eq!(flight.time, 150.0);
    assert_eq!(flight.advance(9.0).count(), 0);
    assert_eq!(flight.time, 150.0);
}

#[test]
fn a_flight_flies_from_liftoff_unless_aborted() {
    let mut flight = Flight::new();
    assert!(!flight.is_flying());
    assert_eq!(flight.advance(20.0).count(), 4);
    assert!(flight.is_flying());
    flight.aborted = true;
    assert!(!flight.is_flying());
}

#[test]
fn a_flight_climbs_and_burns() {
    assert_eq!((altitude(-20.0), speed(-20.0)), (0.0, 0.0));
    assert_eq!((altitude(150.0), speed(150.0)), (200.0, 100.0));
    assert!(altitude(60.0) < altitude(61.0));
    assert_eq!(propellant(-5.0, 0), 100.0);
    assert_eq!(propellant(96.0, 0), 8.0);
    assert_eq!(propellant(150.0, 1), 4.0);
}

#[test]
fn a_flight_only_has_a_past() {
    let mut flight = Flight::new();
    let known = |flight: &Flight| {
        flight
            .history(altitude)
            .iter()
            .filter(|n| !n.is_nan())
            .count()
    };
    assert_eq!(known(&flight), 1);
    let _ = flight.advance(30.0);
    assert_eq!(known(&flight), 6);
    let _ = flight.advance(200.0);
    assert_eq!(known(&flight), 76);
}

#[test]
fn a_clock_counts_down_and_up() {
    assert_eq!(clock_text(-20.0), "T-00:20");
    assert_eq!(clock_text(-0.5), "T-00:01");
    assert_eq!(clock_text(0.0), "T+00:00");
    assert_eq!(clock_text(75.9), "T+01:15");
}

#[test]
fn a_job_waits_works_and_ends() {
    let mut job = Job::new();
    assert!(job.advance(10.0).is_empty());
    assert_eq!(job.phase, Phase::Waiting);
    job.phase = Phase::Working;
    assert!(job.advance(1.0).is_empty());
    assert_eq!(job.advance(0.5), &PLAN[..1]);
    assert_eq!(job.done(), 1);
    assert_eq!(job.advance(60.0), &PLAN[1..]);
    assert_eq!(job.phase, Phase::Done);

    let mut job = Job::new();
    job.finish();
    assert_eq!((job.done(), job.phase), (PLAN.len(), Phase::Done));
}

#[test]
fn a_reply_arrives_in_order_and_in_color() {
    let reply = vec![
        ChatRun::new("Größe "),
        ChatRun::new("matters").highlight(Face::Red),
    ];
    let mut turn = Turn::new("?", reply.clone());
    assert!(turn.arrived().is_empty());
    turn.advance(3.0 / 90.0);
    assert_eq!(turn.arrived()[0].text, "Grö");
    turn.advance(5.0 / 90.0 + 0.001);
    let arrived = turn.arrived();
    assert_eq!(arrived[1].text, "ma");
    assert_eq!(arrived[1].highlight, Some(Face::Red));
    assert!(turn.is_streaming());
    turn.advance(1.0);
    assert!(!turn.is_streaming());
    assert_eq!(turn.arrived().len(), 2);

    assert!(!Turn::new("?", reply).complete().is_streaming());
    assert_eq!(answer(&"Add a test".into())[1].text, "Add a test");
}

fn pattern(row: usize, steps: &[usize]) -> StepPattern {
    let mut cells = vec![vec![false; STEPS]; 4];
    for step in steps {
        cells[row][*step] = true;
    }
    cells
}

#[test]
fn a_sequencer_is_on_time_however_late_it_is_asked() {
    let pattern = pattern(3, &[0, 4]);
    let play = |looks: &[f64]| {
        let mut sequencer = Sequencer::new(1.0);
        let beats = looks
            .iter()
            .map(|now| sequencer.beats(*now, 120.0, &pattern));
        beats.collect::<Vec<_>>().concat()
    };
    let often: Vec<f64> = (0..80).map(|look| 1.0 + f64::from(look) * 0.025).collect();
    let beats = play(&often);
    assert_eq!(beats, play(&[1.0, 1.9, 2.0, 2.975]));
    // At 120 beats a minute a step is an eighth of a second, and a bar takes two.
    let starts: Vec<f64> = beats.iter().map(|beat| beat.start - 1.05).collect();
    assert_eq!(starts.len(), 3);
    for (start, wanted) in starts.iter().zip([0.0, 0.5, 2.0]) {
        assert!((start - wanted).abs() < 1e-9);
    }
    assert!(beats.iter().all(|beat| beat.pitch == 60));
    assert!((beats[0].end - beats[0].start - 0.1).abs() < 1e-9);
}

#[test]
fn a_sequencer_shows_a_step_when_it_sounds() {
    let mut sequencer = Sequencer::new(0.0);
    sequencer.beats(0.0, 120.0, &pattern(0, &[]));
    assert_eq!(sequencer.sounding(0.0), None);
    assert_eq!(sequencer.sounding(0.06), Some(0));
    assert_eq!(sequencer.sounding(0.06), None);
    sequencer.beats(0.5, 120.0, &pattern(0, &[]));
    assert_eq!(sequencer.sounding(0.5), Some(3));
}

#[test]
fn a_trace_holds_still() {
    let wave = |shift: usize| -> Vec<f32> {
        let level = |index| (((index + shift) as f32) * std::f32::consts::TAU / 64.0).sin();
        (0..1024).map(level).collect()
    };
    let (here, there) = (wave(5), wave(40));
    let (here, there) = (steady(&here), steady(&there));
    assert_eq!(here.len(), 512);
    let apart = here.iter().zip(there).map(|(a, b)| (a - b).abs());
    assert!(apart.fold(0.0, f32::max) < 1e-3);
    assert_eq!(steady(&[0.0; 1024]).len(), 512);
    assert!(steady(&[]).is_empty());
}

#[test]
fn loudness_is_the_peak() {
    assert_eq!(loudness(&[0.0; 4]), 0.0);
    assert!((loudness(&[0.1, -0.5, 0.2]) - 70.0).abs() < 1e-3);
    assert_eq!(loudness(&[0.9]), 100.0);
}
