use super::{IqPool, Phase};
use tokio::time::{Duration, Instant};

#[test]
fn waits_for_200_ms_at_each_sample_rate_without_assuming_usb_block_size() {
    for rate in [900_001, 2_000_000, 2_048_000, 2_400_000] {
        let now = Instant::now();
        let mut pool = IqPool::new(rate);
        pool.reset(rate, true);
        let target = (u64::from(rate) * 200).div_ceil(1000) as usize * 2;
        pool.push(vec![1; target - 2], now).unwrap();
        assert_eq!(pool.phase(), Phase::Buffering);
        assert!(pool.deadline().is_none());
        assert!(pool.take(now).is_none());
        pool.push(vec![2; 2], now).unwrap();
        assert_eq!(pool.phase(), Phase::Flowing);
        assert!(pool.buffered_ms() >= 200.0);
        let delivery = pool.take(now).unwrap();
        assert!(delivery.bytes.len() <= kanade_protocol::MAX_SAMPLES * 2);
        assert!(delivery.bytes.len().is_multiple_of(2));
        assert!(pool.deadline().unwrap() - now <= Duration::from_millis(16));
    }
}

#[test]
fn splits_bursts_into_paced_chunks_and_preserves_iq_order() {
    let now = Instant::now();
    let mut pool = IqPool::new(1_000_000);
    pool.reset(1_000_000, true);
    let bytes: Vec<_> = (0..512_000).map(|n| (n % 251) as u8).collect();
    for chunk in bytes.chunks(128_000) {
        pool.push(chunk.to_vec(), now).unwrap();
    }
    let first = pool.take(now).unwrap();
    assert_eq!(first.bytes, bytes[..32_000]);
    assert!(pool.take(now + Duration::from_millis(1)).is_none());
    let second = pool.take(now + Duration::from_millis(16)).unwrap();
    assert_eq!(second.bytes, bytes[32_000..64_000]);
    assert!(!first.discontinuity && !second.discontinuity);
}

#[test]
fn pauses_on_underflow_and_retains_the_tail_until_200_ms_is_refilled() {
    let now = Instant::now();
    let mut pool = IqPool::new(1_000_000);
    pool.reset(1_000_000, true);
    pool.push(vec![7; 500_000], now).unwrap();
    for n in 0..15 {
        assert!(pool.take(now + Duration::from_millis(n * 16)).is_some());
    }
    assert!(pool.take(now + Duration::from_millis(240)).is_none());
    assert_eq!(pool.phase(), Phase::Buffering);
    assert_eq!(pool.queued, 20_000);
    pool.push(vec![9; 379_998], now + Duration::from_millis(250))
        .unwrap();
    assert!(pool.deadline().is_none());
    pool.push(vec![9; 2], now + Duration::from_millis(300))
        .unwrap();
    let resumed = pool.take(now + Duration::from_millis(300)).unwrap();
    assert_eq!(&resumed.bytes[..20_000], &[7; 20_000]);
    assert_eq!(&resumed.bytes[20_000..], &[9; 12_000]);
    assert!(!resumed.discontinuity);
}

#[test]
fn bounds_overruns_in_whole_chunks_and_marks_the_next_delivery() {
    let now = Instant::now();
    let mut pool = IqPool::new(1_000_000);
    pool.reset(1_000_000, true);
    let mut dropped = 0;
    for _ in 0..8 {
        dropped += pool.push(vec![3; 128_000], now).unwrap();
    }
    assert!(dropped > 0);
    assert!(pool.queued <= pool.target + pool.largest_read + pool.chunk);
    assert!(pool.take(now).unwrap().discontinuity);
    assert!(
        !pool
            .take(now + Duration::from_millis(16))
            .unwrap()
            .discontinuity
    );
}

#[test]
fn recovers_missed_deadlines_at_a_bounded_rate_without_clock_drift() {
    let now = Instant::now();
    let mut pool = IqPool::new(1_000_000);
    pool.reset(1_000_000, true);
    pool.push(vec![1; 512_000], now).unwrap();
    pool.take(now).unwrap();
    let late = now + Duration::from_millis(100);
    pool.take(late).unwrap();
    assert!(pool.take(late).is_none());
    assert_eq!(pool.deadline(), Some(late + Duration::from_millis(8)));
    for offset in (8..=72).step_by(8) {
        pool.take(late + Duration::from_millis(offset)).unwrap();
    }
    assert_eq!(pool.deadline(), Some(now + Duration::from_millis(180)));
}

#[test]
fn discards_old_generations_on_stop_or_reset_and_rejects_incomplete_iq_pairs() {
    let now = Instant::now();
    let mut pool = IqPool::new(1_000_000);
    pool.reset(1_000_000, true);
    assert!(pool.push(vec![1], now).is_err());
    assert_eq!(pool.queued, 0);
    pool.push(vec![7; 512_000], now).unwrap();
    pool.reset(1_000_000, false);
    assert_eq!(pool.phase(), Phase::Stopped);
    assert!(pool.take(now).is_none());
    pool.reset(2_048_000, true);
    pool.push(vec![9; pool.target], now).unwrap();
    assert!(pool.take(now).unwrap().bytes.iter().all(|byte| *byte == 9));
}
