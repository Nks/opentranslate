use std::fs;

use opentranslate_harness::Session;

fn ask(session: &mut Session, line: &str) -> Option<String> {
    session.handle_line(line)
}

fn invalid(id: &str) -> String {
    format!(
        concat!(
            r#"{{"t":"error","id":{id},"category":"unknown","name":"Error","#,
            r#""message":"oracle: invalid request line","app_text":"oracle: invalid request line","#,
            r#""detail":null,"rendered":"[unknown] Error: oracle: invalid request line"}}"#
        ),
        id = id
    )
}

#[test]
fn the_data_token_is_expanded_into_seeded_text() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"seed","name":"settings.json","text":"{\"root\":\"<data>\"}"}"#
        ),
        None
    );
    let text = fs::read_to_string(session.data_root().join("settings.json")).unwrap();
    let root = session.data_root().to_string_lossy().into_owned();
    assert_eq!(text, format!(r#"{{"root":"{root}"}}"#));
}

#[test]
fn an_expanded_seed_name_stops_being_seedable() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"seed","name":"<data>/settings.json","text":"{}","id":3}"#
        ),
        Some(invalid("3"))
    );
}

#[test]
fn every_occurrence_of_the_token_is_expanded_in_one_line() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"seed","name":"settings.json","text":"<data>|<data>"}"#
        ),
        None
    );
    let root = session.data_root().to_string_lossy().into_owned();
    let text = fs::read_to_string(session.data_root().join("settings.json")).unwrap();
    assert_eq!(text, format!("{root}|{root}"));
    assert!(!text.contains("<data>"));
}

#[test]
fn a_malformed_line_with_the_token_still_answers_invalid_without_an_id() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        ask(&mut session, r#"{"t":"call","id":<data>}"#),
        Some(invalid("null"))
    );
}
