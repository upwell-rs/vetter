use super::*;

fn key(value: &impl PathKey) -> Segment {
    value.to_segment()
}

#[test]
fn to_segment_string_types_copy_the_text() {
    let expected = Segment::Key("web".into());

    assert_eq!(key(&"web".to_owned()), expected);
    assert_eq!("web".to_segment(), expected);
    assert_eq!(key(&"web"), expected);
    assert_eq!(key(&Box::<str>::from("web")), expected);
    assert_eq!(key(&Arc::<str>::from("web")), expected);
    assert_eq!(key(&Rc::<str>::from("web")), expected);
    assert_eq!(key(&Cow::Borrowed("web")), expected);
    assert_eq!(key(&Cow::<str>::Owned("web".to_owned())), expected);
}

#[test]
fn to_segment_scalars_use_their_display_form() {
    assert_eq!(key(&8_u8), Segment::Key("8".into()));
    assert_eq!(key(&-3_i64), Segment::Key("-3".into()));
    assert_eq!(key(&u128::MAX), Segment::Key(u128::MAX.to_string().into()));
    assert_eq!(key(&7_usize), Segment::Key("7".into()));
    assert_eq!(key(&'k'), Segment::Key("k".into()));
    assert_eq!(key(&true), Segment::Key("true".into()));
    assert_eq!(key(&&&9_i8), Segment::Key("9".into()));
}
