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
