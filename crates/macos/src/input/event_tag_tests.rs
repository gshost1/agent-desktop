use super::*;

#[test]
fn tags_are_scoped_and_thread_local() {
    assert_eq!(TAG.get(), None);
    with(Some(42), || {
        assert_eq!(TAG.get(), Some(42));
        with(None, || assert_eq!(TAG.get(), None));
        with(Some(99), || assert_eq!(TAG.get(), Some(99)));
        assert_eq!(TAG.get(), Some(42));
        assert_eq!(std::thread::spawn(|| TAG.get()).join().unwrap(), None);
    });
    assert_eq!(TAG.get(), None);
}

#[test]
fn unwind_restores_the_previous_tag() {
    assert!(std::panic::catch_unwind(|| with(Some(42), || panic!("interrupted"))).is_err());
    assert_eq!(TAG.get(), None);
}
