//! JW-PARSER-02c: JwEams5Parser.kt isLenient 入口, 未加引号的对象键不应
//! 使整条活动丢失。

use sleepy_jw::parsers::eams5;

#[test]
fn eams5_accepts_unquoted_object_keys() {
    let source = r#"{result:{lessonList:[{name:"高数",weekday:1,startSection:1,
        endSection:2,startWeek:1,endWeek:16,room:"A101",teacher:"张三"}],
        scheduleList:[]}}"#;
    let courses = eams5::generate(source);
    assert_eq!(courses.len(), 1, "{courses:?}");
    assert_eq!(courses[0].name, "高数");
}

#[test]
fn eams5_rejects_invalid_json() {
    assert!(eams5::generate("not json at all").is_empty());
}
