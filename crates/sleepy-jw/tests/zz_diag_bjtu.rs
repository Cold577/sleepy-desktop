//! 临时诊断用, 定位 undergrad_legacy bjtu 块为何产 0 课程; 完成后删除。
use sleepy_jw::parsers::undergrad_legacy;

#[test]
fn diag_bjtu() {
    let html = r#"<table class="table table-bordered">
        <tr>
            <td>第1节</td>
            <td></td>
            <td>3012345 [2019040] 课程名称说明 [K] 第1周 09周 张三老师 教室信息AB101</td>
        </tr>
    </table>"#;
    let courses = undergrad_legacy::generate(html, "bjtu");
    panic!("DIAG courses={courses:?}");
}
