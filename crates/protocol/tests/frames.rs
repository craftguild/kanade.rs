use kanade_protocol::{Frame, FrameError, Header};

fn header() -> Header {
    Header {
        flags: 0,
        generation: 7,
        sample_rate: 2_048_000,
        center_hz: 80_000_000,
        sequence: u64::MAX - 1,
    }
}

#[test]
fn preserves_raw_bytes_and_full_sequence_precision() {
    let bytes = header().encode(&[0, 255, 128, 127]).unwrap();
    let frame = Frame::parse(&bytes).unwrap();
    assert_eq!(frame.header, header());
    assert_eq!(frame.iq, [0, 255, 128, 127]);
}

#[test]
fn rejects_truncation_wrong_versions_and_sample_counts() {
    let valid = header().encode(&[0, 1, 2, 3]).unwrap();
    for end in 0..valid.len() {
        assert!(Frame::parse(&valid[..end]).is_err());
    }
    let mut bad = valid.clone();
    bad[4] = 2;
    assert!(matches!(Frame::parse(&bad), Err(FrameError::Header)));
    bad = valid;
    bad[32] = 3;
    assert!(matches!(Frame::parse(&bad), Err(FrameError::Length)));
    assert!(header().encode(&[1]).is_err());
}
