//! `JwTreewiseJsonCapture.kt`(b356e2349)对位: `scriptFor(type)` 命中
//! `shuwei_new`/`jmu`/`nwpu`/`cumtb`/`ahnu`/`hfu` 六个类型, 模板按
//! `__TREEWISE_TYPE__` 替换成实际类型字符串。本批只落地 `shuwei_new`
//! 这一支(总台账 jw-shuwei-new, FIX_PLAN_v3 批次 5 的子集), 其余五校
//! (jmu/nwpu/cumtb/ahnu/hfu)留给以后批次——`cumtb` 桌面已有
//! `parsers::cumtb` 落地, 但那是旧有 treewise 之外的另一套解析实现,
//! 本文件不改动它。
//!
//! shuwei_new 分支在安卓侧走 `JwParserRegistry.kt:85`
//! `TYPE_SHUWEI_NEW to ::JwEams5Parser` —— 与 `eams5` 共用同一个解析
//! 器, 因为 `snapshot()` 取 `selected.route`(打印课表接口
//! `print-data`)后拿到的响应形态固定是
//! `studentTableVm(s)[].activities[]`(`JwEams5Parser.generateCourseList`
//! 的 AHU print-data 优先分支)。桌面 `parsers::eams5` 已经落地这一形态
//! (`parse_ahu_print_data_activities`), `sleepy_jw::registry.rs:467`
//! 已经把 `"shuwei_new"` 和 `"eams5"` 一起路由到该解析函数——核实后
//! 桌面侧*不缺*这个协议的解析器, 旧版 `plan_JW_SCRIPTS.md` 关于"桌面缺
//! `parsers/shuwei_new.rs`"的描述已过期, 以安卓源码与当前 registry.rs
//! 实况为准, 本文件只补脚本常量与派发, 不重复解析逻辑。

/// `JwTreewiseJsonCapture.FETCH_JS` 把 `__TREEWISE_TYPE__` 替换成字面量
/// `'shuwei_new'` 后的结果, 逐字节移植(夹具锁, 与下方独立转录测试互为
/// 校核)。`onCapturePage` 对 `shuwei_new` 命中时直接
/// `evaluateFetchWithTimeout(wv, FETCH_JS, FETCH_TIMEOUT_MS)`(默认 20s,
/// 对位 `jw_capture_router::DEFAULT_TIMEOUT_MS`), 不含会话态参数(与
/// `cf_new`/`wisedu` 等静态脚本同类)。
pub const FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/shuwei_new_fetch.js");

/// `JwTreewiseJsonCapture.scriptFor(type)` 直译的桌面窄化版: 本批只接
/// `shuwei_new` 这一支, 其余五个 treewise 类型(jmu/nwpu/cumtb/ahnu/hfu)
/// 桌面尚未落地对应脚本常量, 一律返回 `None`(调用方落回既有 Frame 抓
/// 取, 不编造脚本, 不产生比安卓多的行为)。
pub fn script_for(school_type: Option<&str>) -> Option<&'static str> {
    if school_type == Some("shuwei_new") {
        Some(FETCH_JS)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_for_shuwei_new_returns_fetch_js() {
        assert_eq!(script_for(Some("shuwei_new")), Some(FETCH_JS));
    }

    #[test]
    fn script_for_other_treewise_types_returns_none() {
        for ty in ["jmu", "nwpu", "cumtb", "ahnu", "hfu", "other"] {
            assert_eq!(script_for(Some(ty)), None, "type={ty}");
        }
        assert_eq!(script_for(None), None);
    }

    #[test]
    fn fetch_js_carries_substituted_type_literal() {
        assert!(FETCH_JS.contains("var type = 'shuwei_new', finished = false;"));
        assert!(!FETCH_JS.contains("__TREEWISE_TYPE__"));
    }
}
