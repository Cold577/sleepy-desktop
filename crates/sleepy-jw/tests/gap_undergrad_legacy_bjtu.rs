//! G02-031.B: JwUndergradLegacyParser.kt parseBjtuLegacy 回退分支,
//! table.table.table-bordered 逐格正则抽块, 首个非空格(日标签)跳过且
//! 不计 day 自增, 其余格无论是否命中均自增。

use sleepy_jw::parsers::undergrad_legacy;

#[test]
fn undergrad_legacy_parses_bjtu_html_blocks() {
    let html = r#"<table class="table table-bordered">
        <tr>
            <td>第1节</td>
            <td></td>
            <td>3012345 [2019040] 课程名称说明 [K] 第1周 09周 张三老师 教室信息AB101</td>
        </tr>
    </table>"#;
    let courses = undergrad_legacy::generate(html, "bjtu");
    assert_eq!(courses.len(), 1, "{courses:?}");
    let c = &courses[0];
    assert_eq!(c.day, 2);
    assert_eq!(c.start_node, 0);
    assert_eq!(c.start_week, 1);
    assert_eq!(c.end_week, 1);
    assert_eq!(c.name, "课程名称说明");
    assert_eq!(c.room, "AB101");
    assert_eq!(c.teacher, "张三老师");
}

/// 未命中路由协议键时维持恒空(保持既有 jnu/swust 行为不受影响)。
#[test]
fn undergrad_legacy_bjtu_without_table_is_empty() {
    let courses = undergrad_legacy::generate("<html><body>no table here</body></html>", "bjtu");
    assert!(courses.is_empty());
}
