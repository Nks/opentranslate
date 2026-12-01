use opentranslate_harness::Session;

const INVALID_WITH_NULL_ID: &str = r#"{"t":"error","id":null,"category":"unknown","name":"Error","message":"oracle: invalid request line","app_text":"oracle: invalid request line","detail":null,"rendered":"[unknown] Error: oracle: invalid request line"}"#;
const SINGLE_FILE_DUMP: &str = r#"{"t":"dump","id":2,"documents":[{"path":"docs/hello.txt","kind":"file","size":5,"sha256":"185f8db32271fe25f561a6fc938b2e264306ec304eda518007d1764826381969"}]}"#;
const TREE_DUMP: &str = r#"{"t":"dump","id":20,"documents":[{"path":"docs/blank.txt","kind":"file","size":0,"sha256":"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"},{"path":"docs/folder","kind":"dir"},{"path":"docs/hello.txt","kind":"file","size":5,"sha256":"185f8db32271fe25f561a6fc938b2e264306ec304eda518007d1764826381969"},{"path":"docs/link.txt","kind":"symlink","target":"docs/victim.txt"},{"path":"docs/sub","kind":"dir"},{"path":"docs/sub/deep.txt","kind":"file","size":10,"sha256":"1982f7b04416a530fb9f8742f6279636f4807ea2865ea400193e98098d9d077a"},{"path":"docs/victim.txt","kind":"file","size":6,"sha256":"08b884c5acd7ae7e2a3313d111addc07db3ba7b45fba18d0c4f74729b7d33083"},{"path":"docs/😀.txt","kind":"file","size":1,"sha256":"a9f51566bd6705f7ea6ad54bb9deb449f795582d6529a0e22207b8981233ec58"},{"path":"docs/￰.txt","kind":"file","size":1,"sha256":"f67ab10ad4e4c53121b6a5fe4da9c10ddee905b978d3788d2723d7bfacbe28a9"}]}"#;
const SPARSE_DUMP: &str = r#"{"t":"dump","id":9,"documents":[{"path":"docs/blank.txt","kind":"file","size":0,"sha256":"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"},{"path":"docs/sub","kind":"dir"},{"path":"docs/sub/deep.txt","kind":"file","size":10,"sha256":"1982f7b04416a530fb9f8742f6279636f4807ea2865ea400193e98098d9d077a"},{"path":"docs/zeros.bin","kind":"file","size":5,"sha256":"8855508aade16ec573d21e6a485dfd0a7624085c1a14b5ecdd6485de0c6839a4"}]}"#;

fn invalid(id: &str) -> String {
    INVALID_WITH_NULL_ID.replace(r#""id":null"#, &format!(r#""id":{id}"#))
}

fn ask(session: &mut Session, line: &str) -> Option<String> {
    session.handle_line(line)
}

fn dump(session: &mut Session, id: i64) -> String {
    ask(
        session,
        &format!(r#"{{"t":"dump","id":{id},"what":"documents"}}"#),
    )
    .unwrap()
}

#[test]
fn documents_dump_is_empty_until_a_file_line_writes_one() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        ask(&mut session, r#"{"t":"dump","id":1,"what":"documents"}"#).as_deref(),
        Some(r#"{"t":"dump","id":1,"documents":[]}"#)
    );
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"file","path":"docs/hello.txt","text":"Hello"}"#
        ),
        None
    );
    assert_eq!(dump(&mut session, 2), SINGLE_FILE_DUMP);
}

#[test]
fn file_lines_build_a_tree_the_dump_reports_in_utf16_path_order() {
    let mut session = Session::new().unwrap();
    let lines: [&str; 8] = [
        r#"{"t":"file","path":"docs/hello.txt","text":"Hello"}"#,
        r#"{"t":"file","path":"docs/blank.txt","size":0}"#,
        r#"{"t":"file","path":"docs/folder","dir":true}"#,
        r#"{"t":"file","path":"docs/sub/deep.txt","text":"Body bytes"}"#,
        r#"{"t":"file","path":"docs/victim.txt","text":"VICTIM"}"#,
        r#"{"t":"file","path":"docs/link.txt","symlink":"docs/victim.txt"}"#,
        r#"{"t":"file","path":"docs/😀.txt","text":"E"}"#,
        r#"{"t":"file","path":"docs/￰.txt","text":"F"}"#,
    ];
    for line in lines {
        assert_eq!(ask(&mut session, line), None, "line was: {line}");
    }
    assert_eq!(dump(&mut session, 20), TREE_DUMP);
}

#[test]
fn sparse_writes_create_the_declared_byte_count() {
    let mut session = Session::new().unwrap();
    ask(
        &mut session,
        r#"{"t":"file","path":"docs/sub/deep.txt","text":"Body bytes"}"#,
    );
    ask(
        &mut session,
        r#"{"t":"file","path":"docs/zeros.bin","size":5}"#,
    );
    ask(
        &mut session,
        r#"{"t":"file","path":"docs/blank.txt","size":0}"#,
    );
    assert_eq!(dump(&mut session, 9), SPARSE_DUMP);
}

#[test]
fn symlink_targets_stay_data_relative_and_the_victim_is_not_followed() {
    let mut session = Session::new().unwrap();
    ask(
        &mut session,
        r#"{"t":"file","path":"docs/victim.txt","text":"VICTIM"}"#,
    );
    ask(
        &mut session,
        r#"{"t":"file","path":"docs/link.txt","symlink":"docs/victim.txt"}"#,
    );
    let dumped = dump(&mut session, 3);
    assert!(
        dumped.contains(r#"{"path":"docs/link.txt","kind":"symlink","target":"docs/victim.txt"}"#),
        "dump was: {dumped}"
    );
    assert!(
        dumped.contains(r#"{"path":"docs/victim.txt","kind":"file","size":6,"sha256":"08b884c5acd7ae7e2a3313d111addc07db3ba7b45fba18d0c4f74729b7d33083"}"#),
        "dump was: {dumped}"
    );
}

#[test]
fn file_lines_reject_every_shape_outside_the_contract() {
    let mut session = Session::new().unwrap();
    let rejected: [(&str, &str); 14] = [
        ("1", r#"{"t":"file","id":1}"#),
        ("2", r#"{"t":"file","id":2,"path":"notes.txt","text":"x"}"#),
        ("3", r#"{"t":"file","id":3,"path":"docs/","text":"x"}"#),
        (
            "4",
            r#"{"t":"file","id":4,"path":"docs/a/../b","text":"x"}"#,
        ),
        ("5", r#"{"t":"file","id":5,"path":"docs/a.txt"}"#),
        (
            "6",
            r#"{"t":"file","id":6,"path":"docs/a.txt","text":"x","dir":true}"#,
        ),
        (
            "7",
            r#"{"t":"file","id":7,"path":"docs/a.txt","text":"x","size":null}"#,
        ),
        ("8", r#"{"t":"file","id":8,"path":"docs/a.txt","size":"3"}"#),
        ("9", r#"{"t":"file","id":9,"path":"docs/a.txt","size":1.5}"#),
        (
            "10",
            r#"{"t":"file","id":10,"path":"docs/a.txt","size":-1}"#,
        ),
        (
            "11",
            r#"{"t":"file","id":11,"path":"docs/a.txt","dir":false}"#,
        ),
        (
            "12",
            r#"{"t":"file","id":12,"path":"docs/a.txt","symlink":"outside.txt"}"#,
        ),
        (
            "13",
            r#"{"t":"file","id":13,"path":"docs/a.txt","symlink":"docs/"}"#,
        ),
        (
            "14",
            r#"{"t":"file","id":14,"path":"docs/a.txt","text":42}"#,
        ),
    ];
    for (id, line) in rejected {
        assert_eq!(
            ask(&mut session, line).as_deref(),
            Some(&invalid(id)[..]),
            "line was: {line}"
        );
    }
}

#[test]
fn a_failed_file_write_answers_the_file_write_failed_text() {
    let mut session = Session::new().unwrap();
    ask(
        &mut session,
        r#"{"t":"file","path":"docs/dup.txt","text":"D"}"#,
    );
    let response = ask(
        &mut session,
        r#"{"t":"file","id":4,"path":"docs/dup.txt","symlink":"docs/dup.txt"}"#,
    )
    .unwrap();
    assert!(
        response.starts_with(r#"{"t":"error","id":4,"category":"unknown","name":"Error","message":"oracle: file write failed:"#),
        "response was: {response}"
    );
}
