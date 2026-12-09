use kanade_server::{
    channel::{Channel, automatic_rate, available_range, select_center},
    domain::Rf,
};
fn channel(frequency_hz: u32, bandwidth_hz: u32) -> Channel {
    Channel {
        frequency_hz,
        bandwidth_hz,
    }
}
#[test]
fn capture_rate_uses_three_quarters_of_a_known_maximum_or_the_fixed_fallback() {
    assert_eq!(automatic_rate(Some(3_200_000)), 2_400_000);
    assert_eq!(automatic_rate(Some(2_400_000)), 1_800_000);
    assert_eq!(automatic_rate(None), 2_000_000);
    assert_eq!(automatic_rate(Some(0)), 2_000_000);
}
#[test]
fn center_moves_only_when_needed_and_keeps_every_channel_inside_the_usable_capture() {
    let rf = Rf {
        sample_rate_hz: 2_400_000,
        ..Rf::default()
    };
    let first = channel(80_000_000, 200_000);
    assert_eq!(
        select_center(rf, first, &[], 100_000).unwrap(),
        rf.center_hz
    );
    let next = channel(81_900_000, 200_000);
    let center = select_center(rf, next, &[first], 100_000).unwrap();
    assert_ne!(center, rf.center_hz);
    let shifted = Rf {
        center_hz: center,
        ..rf
    };
    assert!(first.fits(shifted));
    assert!(next.fits(shifted));
    assert!(select_center(shifted, channel(82_000_000, 200_000), &[first], 100_000).is_err());
}
#[test]
fn tuning_range_accounts_for_peer_bandwidth_and_returns_to_hardware_limits_without_peers() {
    let peer = channel(80_000_000, 200_000);
    let (low, high) = available_range(2_400_000, 200_000, &[peer], 28_800_000);
    assert_eq!((low, high), (78_088_000, 81_912_000));
    let rf = Rf {
        sample_rate_hz: 2_400_000,
        ..Rf::default()
    };
    for edge in [low, high] {
        let request = channel(edge, 200_000);
        let center = select_center(rf, request, &[peer], 28_800_000).unwrap();
        assert!(request.fits(Rf {
            center_hz: center,
            ..rf
        }));
    }
    assert!(select_center(rf, channel(high + 1, 200_000), &[peer], 28_800_000).is_err());
    let narrower = available_range(2_400_000, 12_500, &[peer], 28_800_000);
    assert!(narrower.0 < low && narrower.1 > high);
    assert_eq!(
        available_range(2_400_000, 200_000, &[], 28_800_000),
        (28_800_000, 1_766_000_000)
    );
}
