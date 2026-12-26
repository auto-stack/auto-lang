extern crate m6_bulk_provider;
extern crate m6_resource_provider;

use m6_bulk_provider::{
    business_calls, eval_mode, reset_counters as reset_bulk_counters, BatchConfig, BatchMode,
    BatchRecord,
};
use m6_resource_provider::{
    check_i32, format_owned_tag, opt_i32, reset_counters as reset_resource_counters,
    session_created, session_drops, session_live, BatchSession,
};

fn main() {
    let cfg = BatchConfig { scale: 2, bias: 7 };

    // V-01: UTF-8 "A中😀\0" (9 bytes), empty string, raw bytes [0x00, 0xFF, 0x7A, 0x00],
    // empty bytes, and ordered BatchRecord slice (single business call per batch).
    reset_bulk_counters();
    let utf8_sample = "A\u{4E2D}\u{1F600}\0";
    assert_eq!(utf8_sample.len(), 9);
    let text_nonempty = cfg.inspect_text(utf8_sample);
    let calls_after_text = business_calls();
    assert_eq!(calls_after_text, 1);

    let text_empty = cfg.inspect_text("");
    assert_eq!(text_empty, 0);

    let bytes_sample = [0x00u8, 0xFFu8, 0x7Au8, 0x00u8];
    let bytes_nonempty = cfg.inspect_bytes(&bytes_sample);
    let bytes_empty = cfg.inspect_bytes(&[]);
    assert_eq!(bytes_empty, 0);

    let recs_a = [
        BatchRecord { id: 1, weight: 10 },
        BatchRecord { id: 2, weight: 20 },
        BatchRecord { id: 3, weight: 30 },
    ];
    let recs_b = [
        BatchRecord { id: 3, weight: 30 },
        BatchRecord { id: 2, weight: 20 },
        BatchRecord { id: 1, weight: 10 },
    ];
    reset_bulk_counters();
    let recs_sum_a = cfg.score_records(&recs_a, BatchMode::Sum);
    let recs_single_batch_calls = business_calls();
    assert_eq!(recs_single_batch_calls, 1);
    let recs_sum_b = cfg.score_records(&recs_b, BatchMode::Sum);
    assert_ne!(recs_sum_a, recs_sum_b);
    let recs_weighted_a = cfg.score_records(&recs_a, BatchMode::Weighted);
    let recs_empty = cfg.score_records(&[], BatchMode::Sum);
    let mode_sum = eval_mode(BatchMode::Sum, 5);
    let mode_weighted = eval_mode(BatchMode::Weighted, 5);

    // V-02: Writable [3, 5, 8] -> [4, 6, 9] on success; empty slice safe.
    let mut xs_ok = [3i32, 5, 8];
    let bump_ok = cfg.bump_slice(&mut xs_ok, 0).expect("bump_ok");
    assert_eq!(xs_ok, [4, 6, 9]);
    let mut xs_empty: [i32; 0] = [];
    let bump_empty = cfg.bump_slice(&mut xs_empty, 0).expect("bump_empty");

    // V-03: Result/Option/RAII handle accounting
    reset_resource_counters();
    assert_eq!(check_i32(0), Ok(0));
    assert_eq!(check_i32(-7), Err(-7));
    assert_eq!(opt_i32(0), Some(0));
    assert_eq!(opt_i32(-1), None);
    {
        let s = BatchSession::open(10);
        assert_eq!(s.read_seed(), 10);
    }
    {
        let s = BatchSession::open(30);
        assert_eq!(s.read_seed(), 30);
        assert_eq!(s.consume_seed(), 150);
    }
    assert!(BatchSession::try_open(-1).is_none());
    {
        let s = BatchSession::try_open(7).expect("try_open(7)");
        assert_eq!(s.read_seed(), 7);
    }
    assert_eq!(BatchSession::open_checked(-1).err(), Some(-7));
    {
        let s = BatchSession::open_checked(40).expect("open_checked(40)");
        assert_eq!(s.read_seed(), 40);
    }
    let tag_ok = format_owned_tag(1474).expect("tag_ok");
    assert_eq!(tag_ok, "tag:1474");
    assert_eq!(format_owned_tag(-1), Err(-7));

    println!(
        "{{\"text_nonempty\":{},\"text_empty\":{},\"bytes_nonempty\":{},\"bytes_empty\":{},\"recs_sum_a\":{},\"recs_sum_b\":{},\"recs_weighted_a\":{},\"recs_empty\":{},\"recs_single_batch_calls\":{},\"mode_sum\":{},\"mode_weighted\":{},\"bump_ok\":{},\"bump_ok_elems\":[{},{},{}],\"bump_empty\":{},\"session_created\":{},\"session_drops\":{},\"session_live\":{},\"tag_ok_len\":{}}}",
        text_nonempty,
        text_empty,
        bytes_nonempty,
        bytes_empty,
        recs_sum_a,
        recs_sum_b,
        recs_weighted_a,
        recs_empty,
        recs_single_batch_calls,
        mode_sum,
        mode_weighted,
        bump_ok,
        xs_ok[0],
        xs_ok[1],
        xs_ok[2],
        bump_empty,
        session_created(),
        session_drops(),
        session_live(),
        tag_ok.len()
    );
}
