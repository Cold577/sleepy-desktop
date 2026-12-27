//! 安卓各协议的 JSON 入口合同，经过生产工厂同时检查课程和诊断。
use sleepy_jw::registry::run_factory;

#[test]
fn lenient_parsers_accept_unquoted_keys() {
    let fixtures = [
        (
            "boya_pp",
            "rows",
            include_str!(
                "../../../tests/fixtures/android/jw/fixtures/boya_pp/ysu-2026-2027-1.json"
            ),
        ),
        (
            "chaoxing",
            "rows",
            r#"{"rows":[{"kcmc":"数学","xingqi":7,"xjc":3,"zcstr":"1"}]}"#,
        ),
        (
            "cqu",
            "classTimetableVOList",
            include_str!("../../../tests/fixtures/android/my_table_cqu.json"),
        ),
        (
            "neu",
            "datas",
            include_str!("../../../tests/fixtures/android/jw/fixtures/neu/courses.sample.json"),
        ),
        (
            "qz_app",
            "weeks",
            r#"{"weeks":[{"data":[{"courses":[{"classWeek":"1-4","classTime":"10304","courseName":"数学"}]}]}]}"#,
        ),
        (
            "scu",
            "dateList",
            include_str!("../../../tests/fixtures/android/jw/fixtures/scu/courses.sample.json"),
        ),
        (
            "seu",
            "datas",
            r#"{"datas":{"xskcb":{"rows":[{"KCM":"物理","SKXQ":2,"KSJC":1,"JSJC":2,"ZCMC":"2-3周"}]}}}"#,
        ),
        (
            "wisedu",
            "datas",
            include_str!("../../../tests/fixtures/android/xskcb_heu.json"),
        ),
        (
            "yethan",
            "data",
            include_str!("../../../tests/fixtures/android/jw_fixtures/yethan-schedule.json"),
        ),
    ];
    for (ty, key, source) in fixtures {
        let bare = source.replacen(&format!(r#""{key}""#), key, 1);
        assert_ne!(bare, source, "{ty}");
        let mut expected = run_factory(ty, source);
        assert!(!expected.courses.is_empty(), "{ty}");
        // JwBoyaPpParser.kt:54-61 按带引号的原文识别静态特征。
        if ty == "boya_pp" {
            expected.confidence = 0;
            expected
                .matched_features
                .retain(|hit| hit != "boya_pp:rows");
        }
        let actual = run_factory(ty, &bare);
        assert_eq!(actual.courses, expected.courses, "{ty}");
        assert_eq!(actual.confidence, expected.confidence, "{ty}");
        assert_eq!(actual.matched_features, expected.matched_features, "{ty}");
        assert_eq!(actual.exception, None, "{ty}");
        assert!(
            run_factory(ty, &format!("{bare}x")).courses.is_empty(),
            "{ty}"
        );
    }
}
