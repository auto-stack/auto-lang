//! Standalone host checks. Prepare with rustc --edition=2021 --test.
include!("aace_app_host.rs");

static STRINGS: &[&str] = &["", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "+", "xyz"];
static ASCII_KEYS: [i32; 128] = {
    let mut keys = [1; 128];
    let mut i = 0;
    while i < 10 {
        keys[48 + i] = -(i as i32 + 1);
        i += 1;
    }
    keys[43] = -11;
    keys
};
static FLOATS: &[f64] = &[0.0];
fn storage_get(_: &str) -> String {
    "7".into()
}
fn storage_set(_: &str, _: &str) {
    panic!("unexpected store")
}

#[test]
fn round_preserves_handle_types_and_rounds_ties_away_from_zero() {
    let mut arena = Arena::default();
    for (input, expected) in [(2.5, 3.0), (-2.5, -3.0), (4.49, 4.0), (-4.49, -4.0)] {
        let original = arena.put_f(input);
        let rounded = arena.apply(13, original, 0, 0);
        assert_eq!(arena.f(rounded), expected);
        assert_eq!(arena.f(original), input);
    }
}

#[test]
fn constants_are_canonical_across_producers() {
    let mut a = Arena::default();
    assert_eq!(a.put_s("".into()), 0);
    assert_eq!(a.put_s("+".into()), -11);
    assert_eq!(a.apply(11, 0, 0, 0), -8);
    for d in 0..10 {
        assert_eq!(a.apply(8, d, 0, 0), -1 - d);
    }
    let input = a.put_s("a5+中".into());
    assert_eq!(a.apply(6, input, 1, 2), -6);
    assert_eq!(a.apply(6, input, 2, 3), -11);
    assert_eq!(a.apply(5, 0, input, 0), input);
    assert_eq!(a.apply(5, input, 0, 0), input);
    assert_eq!(a.strings.len(), 1);
    let other = a.put_s("xyz".into());
    assert_eq!(a.apply(20, -12, other, 0), 1);
    assert_eq!(a.apply(20, -1, -2, 0), 0);
    assert_eq!(a.apply(21, -1, -2, 0), 1);
    assert_eq!(a.apply(22, -1, -2, 0), 0);
    assert_eq!(a.apply(24, -1, -2, 0), 1);
}

#[test]
fn slice_matches_unicode_scalar_oracle() {
    for text in ["", "9", "x", "123456789", "🚀🚀", "5加6", "a\u{0301}2!🚀"] {
        let mut a = Arena::default();
        let x = a.put_s(text.into());
        assert_eq!(a.apply(7, x, 0, 0), text.chars().count() as i32);
        for start in -2..12 {
            for end in -2..12 {
                let actual = a.apply(6, x, start, end);
                let (u,v) = (start.max(0) as usize, end.max(0) as usize);
                let expected: String = text.chars().skip(u).take(v.saturating_sub(u)).collect();
                assert_eq!(a.s(actual), expected, "{text}[{start}..{end}]");
            }
        }
    }
}

#[test]
fn overflow_and_budget_failures_are_sticky_and_local() {
    invoke(|| {
        let parent = heap(|a| a.put_s("outer".into()));
        invoke(|| heap(|a| {
            assert_eq!(a.apply(62, i32::MAX, 2, 0), 0);
            assert_eq!(a.apply(51, 0, 0, 0), 1);
            assert_eq!(a.apply(12, 0, 0, 0), 0);
        }));
        heap(|a| {
            assert_eq!(a.s(parent), "outer");
            assert!(!a.failed);
            a.spent = 64 * 1024 * 1024;
            assert_eq!(a.put_s("long".into()), 0);
            assert!(a.failed);
        });
    });
    invoke(|| heap(|a| {
        assert!(!a.failed);
        a.apply(52, 0, 0, 0);
        assert_eq!(a.apply(51, 0, 0, 0), 1);
        assert_eq!(a.apply(12, 0, 0, 0), 0);
    }));
}


#[test]
fn list_aliases_share_updates_and_reject_invalid_access() {
    let mut a = Arena::default();
    let xs = a.apply(70, 0, 0, 0);
    let alias = xs;
    a.apply(71, xs, -7, 0);
    a.apply(71, alias, 20, 0);
    assert_eq!(a.apply(73, xs, 0, 0), 2);
    assert_eq!(a.apply(74, alias, 0, 0), -7);
    a.apply(75, xs, 1, 25);
    assert_eq!(a.apply(72, alias, 0, 0), 25);
    assert_eq!(a.apply(76, xs, 0, 0), -7);
    assert!(a.list(alias).is_empty());
    assert!(!a.failed);

    for (op, handle, index) in [(72, 1, 0), (74, 0, 0), (74, 1, -1), (75, 1, 0), (76, 1, 0)] {
        let mut a = Arena::default();
        a.put_list(vec![]);
        assert_eq!(a.apply(op, handle, index, 42), 0);
        assert!(a.failed);
        assert_eq!(a.apply(71, 1, 7, 0), 0);
        assert!(a.list(1).is_empty());
    }
}

#[test]
fn number_conversions_power_and_bad_input() {
    let mut a = Arena::default();
    assert_eq!(a.apply(17, -3, 0, 0), 1);
    assert_eq!(a.apply(17, -11, 0, 0), 0);
    let base = a.apply(18, -3, 0, 0);
    let exp = a.apply(18, -4, 0, 0);
    let power = a.apply(15, base, exp, 0);
    assert_eq!(a.f(power), 8.0);
    assert!(!a.failed);
    assert_eq!(a.apply(18, -12, 0, 0), 0);
    assert!(a.failed);
}

#[test]
fn clock_uses_epoch_seconds_and_utf8_substrings() {
    let mut a = Arena::default();
    let now = || std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let before = now();
    let stamp = a.apply(77, 0, 0, 0) as u64;
    assert!((before..=now()).contains(&stamp));
    let text = a.put_s("闹钟 06:30".into());
    let fragment = a.put_s("钟 06".into());
    assert_eq!(a.apply(78, text, fragment, 0), 1);
    assert_eq!(a.apply(78, fragment, text, 0), 0);
    assert!(!a.failed);
}
