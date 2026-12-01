use super::NodeKey;

#[test]
fn a_key_round_trips_through_snake_case_json() {
    let key = NodeKey::Token {
        pid: 42,
        token: "axtok1:00ff".into(),
    };
    let wire = serde_json::to_string(&key).unwrap();
    assert_eq!(wire, r#"{"type":"token","pid":42,"token":"axtok1:00ff"}"#);
    assert_eq!(serde_json::from_str::<NodeKey>(&wire).unwrap(), key);
    assert_eq!(key.pid(), 42);
}
