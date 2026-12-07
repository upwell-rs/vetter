use super::*;

fn path(innermost_first: Vec<Segment>) -> Path {
    let mut path = Path::default();

    for segment in innermost_first {
        path.push_outer(segment);
    }

    path
}

#[test]
fn segments_display() {
    assert_eq!(Segment::Field("port").to_string(), "port");
    assert_eq!(Segment::Index(3).to_string(), "[3]");
    assert_eq!(Segment::Key("web".into()).to_string(), "web");
    assert_eq!(Segment::Key("a.b".into()).to_string(), "[\"a.b\"]");
}

#[test]
fn keys_that_are_not_identifiers_display_quoted_and_escaped() {
    let long = "k".repeat(100);
    let cases = [
        ("a.b", "[\"a.b\"]"),
        ("", "[\"\"]"),
        ("9lives", "[\"9lives\"]"),
        ("with space", "[\"with space\"]"),
        ("say \"hi\"", "[\"say \\\"hi\\\"\"]"),
        ("line\nbreak\u{1b}[0m", "[\"line\\nbreak\\u{1b}[0m\"]"),
        ("naïve", "[\"naïve\"]"),
    ];

    for (key, expected) in cases {
        assert_eq!(
            Segment::Key(key.into()).to_string(),
            expected,
            "key {key:?}"
        );
    }

    assert_eq!(
        Segment::Key(long.as_str().into()).to_string(),
        format!("[\"{}…\"]", "k".repeat(64))
    );
}

#[test]
fn identifier_keys_display_with_a_dot_and_the_segment_keeps_the_exact_key() {
    let exact = "a.b";
    let path = path(vec![Segment::Key(exact.into()), Segment::Field("servers")]);
    let keys: Vec<_> = path.segments().collect();

    assert_eq!(keys.len(), 2);
    assert_eq!(path.to_string(), "servers[\"a.b\"]");
    assert_eq!(keys[1], &Segment::Key(exact.into()));
    assert_eq!(Segment::Key("_web9".into()).to_string(), "_web9");
    assert_eq!(Segment::Key("k".repeat(64).into()).to_string().len(), 64);
}

#[test]
fn a_path_starting_at_a_key_has_no_leading_separator() {
    let cases = [
        (vec![Segment::Key("web".into())], "web"),
        (
            vec![Segment::Field("port"), Segment::Key("web".into())],
            "web.port",
        ),
        (
            vec![Segment::Key("web".into()), Segment::Field("a")],
            "a.web",
        ),
        (
            vec![Segment::Key("web".into()), Segment::Key("a".into())],
            "a.web",
        ),
        (vec![Segment::Key("a.b".into())], "[\"a.b\"]"),
        (
            vec![Segment::Field("port"), Segment::Key("a.b".into())],
            "[\"a.b\"].port",
        ),
        (
            vec![Segment::Key("a.b".into()), Segment::Field("a")],
            "a[\"a.b\"]",
        ),
        (
            vec![Segment::Key("web".into()), Segment::Index(0)],
            "[0].web",
        ),
    ];

    for (innermost_first, expected) in cases {
        assert_eq!(path(innermost_first).to_string(), expected);
    }
}

#[test]
fn quoted_keys_cut_at_64_characters_not_bytes() {
    let euros = "€".repeat(100);
    let whole = "-".repeat(64);
    let cut = "-".repeat(65);

    assert_eq!(
        Segment::Key(euros.as_str().into()).to_string(),
        format!("[\"{}…\"]", "€".repeat(64))
    );
    assert_eq!(
        Segment::Key(whole.as_str().into()).to_string(),
        format!("[\"{whole}\"]")
    );
    assert_eq!(
        Segment::Key(cut.as_str().into()).to_string(),
        format!("[\"{whole}…\"]")
    );
}

#[test]
fn display_joins_fields_with_dots() {
    let path = path(vec![
        Segment::Field("port"),
        Segment::Field("tls"),
        Segment::Field("server"),
    ]);

    assert_eq!(path.to_string(), "server.tls.port");
}

#[test]
fn display_shows_indexes_and_keys() {
    let indexed = path(vec![
        Segment::Field("name"),
        Segment::Index(3),
        Segment::Field("items"),
    ]);
    let keyed = path(vec![
        Segment::Field("port"),
        Segment::Key("web".into()),
        Segment::Field("servers"),
    ]);

    assert_eq!(indexed.to_string(), "items[3].name");
    assert_eq!(keyed.to_string(), "servers.web.port");
}

#[test]
fn display_of_empty_path_is_empty() {
    assert_eq!(Path::default().to_string(), "");
}

#[test]
fn outer_segments_come_first() {
    let path = path(vec![Segment::Field("inner"), Segment::Field("outer")]);
    let order: Vec<_> = path.segments().cloned().collect();

    assert_eq!(order, [Segment::Field("outer"), Segment::Field("inner")]);
}

#[test]
fn debug_prints_the_display_form_outermost_first() {
    let long = "k".repeat(100);
    let plain = path(vec![
        Segment::Field("port"),
        Segment::Field("web"),
        Segment::Field("servers"),
    ]);
    let quoted = path(vec![
        Segment::Key(long.as_str().into()),
        Segment::Field("m"),
    ]);

    assert_eq!(format!("{plain:?}"), "Path(\"servers.web.port\")");
    assert_eq!(format!("{:?}", Path::default()), "Path(\"\")");
    assert_eq!(
        format!("{quoted:?}"),
        format!("Path({:?})", format!("m[\"{}…\"]", "k".repeat(64)))
    );
}
