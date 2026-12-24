use kanade_nr_eval::noise::{NoiseConfig, NoiseMode, NoiseSchedule, Variation};

#[test]
fn specified_is_constant_and_seed_defaults_to_one() {
    let config = NoiseConfig::default();
    assert_eq!(config.seed, 1);
    let schedule = NoiseSchedule::new(config, 10.0).unwrap();
    for time in [-1.0, 0.0, 0.25, 4.0, 10.0, 11.0] {
        assert_eq!(schedule.snr_at(time), 20.0);
    }
}
#[test]
fn range_is_seed_reproducible_and_transition_mode_does_not_change_targets() {
    let config = NoiseConfig {
        mode: NoiseMode::Range,
        seed: 0,
        range_db: [-5.0, 25.0],
        interval_seconds: 0.7,
        ..Default::default()
    };
    let continuous = NoiseSchedule::new(config.clone(), 4.0).unwrap();
    let step = NoiseSchedule::new(
        NoiseConfig {
            variation: Variation::Step,
            ..config.clone()
        },
        4.0,
    )
    .unwrap();
    let repeated = NoiseSchedule::new(config.clone(), 4.0).unwrap();
    assert_eq!(
        serde_json::to_value(&continuous).unwrap(),
        serde_json::to_value(repeated).unwrap()
    );
    assert_eq!(
        continuous
            .points
            .iter()
            .map(|x| x.snr_db)
            .collect::<Vec<_>>(),
        step.points.iter().map(|x| x.snr_db).collect::<Vec<_>>()
    );
    let other = NoiseSchedule::new(NoiseConfig { seed: 99, ..config }, 4.0).unwrap();
    assert_ne!(continuous.points[0].snr_db, other.points[0].snr_db);
    for n in 0..4000 {
        let value = continuous.snr_at(n as f64 / 1000.0);
        assert!((-5.0..=25.0).contains(&value));
    }
    assert!(
        continuous
            .points
            .windows(2)
            .any(|x| x[0].snr_db > x[1].snr_db)
    );
    assert!(
        continuous
            .points
            .windows(2)
            .any(|x| x[0].snr_db < x[1].snr_db)
    );
}
#[test]
fn step_holds_and_continuous_has_smooth_boundary_derivatives() {
    for variation in [Variation::Step, Variation::Continuous] {
        let schedule = NoiseSchedule::new(
            NoiseConfig {
                mode: NoiseMode::Range,
                variation,
                ..Default::default()
            },
            8.0,
        )
        .unwrap();
        for index in 0..3 {
            let time = index as f64 * 2.0;
            let current = schedule.points[index].snr_db;
            assert!((schedule.snr_at(time) - current).abs() < 1e-10);
            if variation == Variation::Step {
                assert_eq!(schedule.snr_at(time + 1.999), current);
            } else {
                let mean = (current + schedule.points[index + 1].snr_db) * 0.5;
                assert!((schedule.snr_at(time + 1.0) - mean).abs() < 1e-10);
                let end = schedule.points[index + 1].snr_db;
                assert!((schedule.snr_at(time + 2.0 - 1e-5) - end).abs() < 1e-7);
            }
        }
    }
}
#[test]
fn invalid_ranges_and_intervals_are_rejected() {
    for config in [
        NoiseConfig {
            range_db: [30.0, 10.0],
            ..Default::default()
        },
        NoiseConfig {
            interval_seconds: 0.0,
            ..Default::default()
        },
        NoiseConfig {
            snr_db: f64::NAN,
            ..Default::default()
        },
    ] {
        assert!(NoiseSchedule::new(config, 1.0).is_err());
    }
}

#[test]
fn inclusive_snr_limits_equal_ranges_and_seed_extremes_are_supported() {
    for db in [-100.0, 150.0] {
        for seed in [0, u64::MAX] {
            let schedule = NoiseSchedule::new(
                NoiseConfig {
                    mode: NoiseMode::Range,
                    range_db: [db, db],
                    seed,
                    interval_seconds: 10.0,
                    ..Default::default()
                },
                0.1,
            )
            .unwrap();
            for t in [-1.0, 0.0, 0.05, 0.1, 1.0] {
                assert_eq!(schedule.snr_at(t), db);
            }
        }
    }
    for db in [-100.0001, 150.0001, f64::NEG_INFINITY, f64::INFINITY] {
        assert!(
            NoiseSchedule::new(
                NoiseConfig {
                    snr_db: db,
                    ..Default::default()
                },
                1.0
            )
            .is_err()
        );
    }
}

#[test]
fn invalid_durations_and_excessive_target_counts_fail_without_allocation() {
    for duration in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(NoiseSchedule::new(NoiseConfig::default(), duration).is_err());
    }
    assert!(
        NoiseSchedule::new(
            NoiseConfig {
                mode: NoiseMode::Range,
                interval_seconds: f64::MIN_POSITIVE,
                ..Default::default()
            },
            1.0
        )
        .is_err()
    );
    assert!(
        NoiseSchedule::new(
            NoiseConfig {
                mode: NoiseMode::Range,
                interval_seconds: 0.000001,
                ..Default::default()
            },
            2.0
        )
        .is_err()
    );
}

#[test]
fn schedule_clamps_padding_and_assigns_exact_step_boundaries_to_the_next_target() {
    for variation in [Variation::Step, Variation::Continuous] {
        let schedule = NoiseSchedule::new(
            NoiseConfig {
                mode: NoiseMode::Range,
                interval_seconds: 0.25,
                variation,
                ..Default::default()
            },
            1.0,
        )
        .unwrap();
        assert_eq!(schedule.snr_at(-10.0), schedule.snr_at(0.0));
        assert_eq!(schedule.snr_at(10.0), schedule.snr_at(1.0));
        for index in 0..=4 {
            assert_eq!(
                schedule.snr_at(index as f64 * 0.25),
                schedule.points[index].snr_db
            );
        }
        if variation == Variation::Step {
            assert_eq!(schedule.snr_at(0.25 - 1e-12), schedule.points[0].snr_db);
        }
    }
}
