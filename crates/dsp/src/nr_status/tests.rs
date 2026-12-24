use super::*;
#[test]
fn history_keeps_only_transitions_in_sample_order_and_is_bounded() {
    let initial = NrStatus {
        main: NrApplication::WarmingUp,
        side: NrApplication::Unsynchronized,
        delay_seconds: 0.02,
    };
    let mut value = NrDiagnostics::new(initial);
    for n in 1..=300 {
        let status = NrStatus {
            side: if n % 2 == 0 {
                NrApplication::Active
            } else {
                NrApplication::Unsynchronized
            },
            ..initial
        };
        value.update(status, 2, n);
        value.update(status, 2, n);
    }
    let events: Vec<_> = value.history().collect();
    assert_eq!(events.len(), 128);
    assert!(
        events
            .windows(2)
            .all(|p| p[0].input_sample < p[1].input_sample && p[0].sequence + 1 == p[1].sequence)
    );
    value.reset(3);
    let events: Vec<_> = value.history().collect();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].epoch, 3);
    assert!(events[0].previous.is_none());
}
