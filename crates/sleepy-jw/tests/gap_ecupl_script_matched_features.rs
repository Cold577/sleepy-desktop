//! G02-010.F: JwEcuplScriptParser.kt matchedFeatures 固定顺序输出四类
//! 标记, r6 标注命中的时段数量, 无命中回落占位守卫标签。

use sleepy_jw::ecupl::script as ecupl_script;

#[test]
fn ecupl_script_matched_features_lists_markers_in_order() {
    let source = r#"<script language="JavaScript">
        new CourseTable('2026-02-23', [[800,845],[900,945]]);
        addActivityByTime(newActivity("张三","高数","A101","0101-1",2));
    </script>"#;
    let features = ecupl_script::matched_features(source);
    assert_eq!(
        features,
        vec![
            "ecupl-script:r5-newCourseTable".to_string(),
            "ecupl-script:r6-timePairs(2)".to_string(),
            "ecupl-script:r7-newActivity".to_string(),
            "ecupl-script:script-language-javascript".to_string(),
        ]
    );
}

#[test]
fn ecupl_script_matched_features_falls_back_to_guard() {
    assert_eq!(
        ecupl_script::matched_features("no markers here"),
        vec!["guard:no-ecupl-script-markers".to_string()]
    );
}
