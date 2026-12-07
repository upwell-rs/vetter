use super::*;

#[test]
fn plain_patterns_are_wrapped_in_a_group() {
    assert_eq!(anchored("[a-z]+"), "^(?:[a-z]+)$");
    assert_eq!(anchored("cat|dog"), "^(?:cat|dog)$");
}

#[cfg(feature = "regex")]
#[test]
fn a_trailing_verbose_comment_cannot_swallow_the_anchor() {
    for (source, whole) in [
        ("(?x)a # comment", "^(?:(?x)a # comment\n)$"),
        ("(?x) [a-z]+ # letters", "^(?:(?x) [a-z]+ # letters\n)$"),
        ("(?x)a # comment\nb", "^(?:(?x)a # comment\nb)$"),
        ("(?x)a # comment\n", "^(?:(?x)a # comment\n\n)$"),
        ("a#b", "^(?:a#b)$"),
    ] {
        let anchored = anchored(source);

        assert_eq!(anchored, whole, "{source:?}");
        assert!(regex_syntax::parse(&anchored).is_ok(), "{source:?}");
    }
}
