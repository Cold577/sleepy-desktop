//! 教务抓取路由(纯函数): 对位安卓基线(b356e2349) JwWebViewLoginScreen.kt
//! onCapturePage 内 CaptureBar 点击处理的整条判定链(:601-833), 决定点击
//! "导入此页"后应走哪条抓取路径与超时。只做路由判定, 不含任何脚本内容
//! (各 *_FETCH_JS 仍由宿主/各 Capture 模块持有), 也不发起任何 I/O。
//!
//! 对应总台账 G05-081(:601-653 分页/JSON/65s 判定骨架)、G05-083(:688-800
//! 各校定制协议顺序)、G05-084(:798-843 EAMS5/AHU/正方终判)。顺序即安卓行
//! 为的一部分, 严禁重排、严禁新增安卓没有的分支。
//!
//! 第一提交落 G05-081 骨架(分享链接、拾光树状 JSON、分页、JSON、
//! buaa/ustc/fdu、school_api)。本提交接入 G05-083: 拾光通用适配脚本
//! (sg_asset)与 14 个分校定制单类型分支(wisedu/neu/seu/nuit/kust/
//! yethan/cqu/cf_new/whut/chaoxing/boya_pp/qz_app/bjtu), 插在上一批与
//! 末尾 `Frame` 兜底之间, 顺序与安卓逐项对齐。G05-084(classic_eams/
//! eams5/AHU/正方终判)留给下一提交。
//!
//! 已知缺口: sg_asset 分支安卓侧依赖会话态(候选适配器列表 sgAdapters、
//! 已选适配器 sgAdapterChoice、文档是否已用过 sgDocumentUsed), 这些状态
//! 桌面仍未落地到本模块可读的纯输入里; 本模块只产出"应走 sg_asset 分
//! 支"这一判定与其 120s 超时, 具体二次选择/刷新重试提示不在本模块范
//! 围, 由接线方处理。
//!
//! 主程序接线缺口(本批不做, 仅在此注明): crates/sleepy-app/src/host/
//! jw_fetch_runtime.rs 的 `evaluate_fetch_with_timeout` 目前只接收"已选脚
//! 本+已选超时", 没有调用本模块的 `route()` 做选择; 真正接线需在触发抓取
//! 的调用点先取 `school.ty.as_deref()`、当前页面地址(JwFetchRuntime::
//! current_url)、`school.enable_fetch`、`school.url` 四项传入
//! `jw_capture_router::route(..)`, 按返回的 `CaptureRoute` 取出对应脚本模
//! 板字符串后再调用 `evaluate_fetch_with_timeout(script, decision.timeout_ms, ...)`。

use crate::parsers::chaoxing_share::is_share_url;

/// FETCH_TIMEOUT_MS(JwWebViewLoginScreen.kt:93)。未命中分页/JSON/拾光分支
/// 时的默认超时。
pub const DEFAULT_TIMEOUT_MS: i64 = 20_000;

/// JwPagedSchoolCapture / JwJsonSchoolCapture 命中时, evaluateFetchWithTimeout
/// 均显式传 65_000L(:626、630), 覆盖默认超时。
pub const PAGED_OR_JSON_TIMEOUT_MS: i64 = 65_000;

/// SG_ASSET_TIMEOUT_MS(JwWebViewLoginScreen.kt:96): 拾光适配脚本逐周请求
/// 可达 60s+, 独立于默认超时与分页/JSON 超时。
pub const SG_ASSET_TIMEOUT_MS: i64 = 120_000;

/// JwTreewiseJsonCapture.scriptFor(:5-7) 命中类型集合, 插入序与安卓
/// setOf(...) 字面量一致(集合本身无序, 但取值逐字核对)。
const TREEWISE_TYPES: [&str; 6] = ["shuwei_new", "jmu", "nwpu", "cumtb", "ahnu", "hfu"];

/// JwPagedSchoolCapture.scriptFor(:7-9) 命中类型。
const PAGED_TYPES: [&str; 2] = ["fstvc", "gdbh"];

/// JwJsonSchoolCapture.scriptFor(:5-7) 命中类型。
const JSON_SCHOOL_TYPES: [&str; 4] = ["sustech", "shsmu", "ygu", "zju_post"];

/// JwSchoolApiCapture.scriptFor(:7-10): sues 走独立脚本(JwSuesCaptureScript),
/// 其余三校共享 SCHOOL_API_FETCH_JS 模板, 路由判定上二者同归一个分支。
const SCHOOL_API_TYPES: [&str; 4] = ["sues", "ccibe", "cppu", "jlu_post"];

/// 路由判定结果应走的抓取路径(不含脚本内容)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureRoute {
    /// JwChaoxingShareCapture: type == chaoxing_share, 或当前地址命中分享链
    /// 接 URL 正则(不看 type, 可覆盖任意已选学校)。
    ChaoxingShare,
    /// JwTreewiseJsonCapture: shuwei_new/jmu/nwpu/cumtb/ahnu/hfu。
    TreewiseJson,
    /// JwPagedSchoolCapture: fstvc/gdbh, 65s。
    Paged,
    /// JwJsonSchoolCapture: sustech/shsmu/ygu/zju_post, 65s。
    JsonSchool,
    /// JwBuaaCapture: buaa。
    Buaa,
    /// JwUstcCapture: ustc。
    Ustc,
    /// type == fdu, JwFduCapture.FETCH_JS。
    Fdu,
    /// JwSchoolApiCapture: sues(独立脚本)/ccibe/cppu/jlu_post(共享模板)。
    SchoolApi,
    /// type == sg_asset。桌面缺候选适配器等会话态, 见模块顶部说明。
    SgAsset,
    Wisedu,
    Neu,
    Seu,
    Nuit,
    Kust,
    Yethan,
    Cqu,
    CfNew,
    Whut,
    Chaoxing,
    BoyaPp,
    QzApp,
    Bjtu,
    /// 本提交暂未实现的其余分支(G05-083/G05-084)一律落在这里兜底; 后续
    /// 提交会把真正命中的分支插在此兜底之前。
    Frame,
}

/// 路由判定结果: 该走哪条路径 + 对应超时。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureRouteDecision {
    pub route: CaptureRoute,
    pub timeout_ms: i64,
}

impl CaptureRouteDecision {
    fn new(route: CaptureRoute, timeout_ms: i64) -> Self {
        Self { route, timeout_ms }
    }
}

/// onCapturePage(:601-833) 判定链直译(本提交覆盖 :613-683 段)。
///
/// - `school_type`: school.type(即 `School.ty`)。
/// - `current_url`: 当前 WebView 地址(wv.url), 对位
///   `JwFetchRuntime::current_url`, 非学校目录里登记的 `school.url`。
/// - `enable_fetch`: school.enableFetch, 本提交暂未消费(classic_eams 分支
///   在后续提交加入)。
/// - `school_url`: 学校目录登记地址(School.url), 本提交暂未消费(EAMS5/AHU
///   分支在后续提交加入)。
pub fn route(
    school_type: Option<&str>,
    current_url: &str,
    enable_fetch: bool,
    school_url: &str,
) -> CaptureRouteDecision {
    use CaptureRoute::*;
    let _ = (enable_fetch, school_url);

    // :613-614 — type 或 URL 正则任一命中即走分享接口, 优先级最高(可覆盖
    // 任意已选学校, 因为分享链接本就与当前选校无关)。
    if school_type == Some("chaoxing_share") || is_share_url(current_url) {
        return CaptureRouteDecision::new(ChaoxingShare, DEFAULT_TIMEOUT_MS);
    }
    if let Some(ty) = school_type {
        if TREEWISE_TYPES.contains(&ty) {
            return CaptureRouteDecision::new(TreewiseJson, DEFAULT_TIMEOUT_MS);
        }
        if PAGED_TYPES.contains(&ty) {
            return CaptureRouteDecision::new(Paged, PAGED_OR_JSON_TIMEOUT_MS);
        }
        if JSON_SCHOOL_TYPES.contains(&ty) {
            return CaptureRouteDecision::new(JsonSchool, PAGED_OR_JSON_TIMEOUT_MS);
        }
        if ty == "buaa" {
            return CaptureRouteDecision::new(Buaa, DEFAULT_TIMEOUT_MS);
        }
        if ty == "ustc" {
            return CaptureRouteDecision::new(Ustc, DEFAULT_TIMEOUT_MS);
        }
        if ty == "fdu" {
            return CaptureRouteDecision::new(Fdu, DEFAULT_TIMEOUT_MS);
        }
        if SCHOOL_API_TYPES.contains(&ty) {
            return CaptureRouteDecision::new(SchoolApi, DEFAULT_TIMEOUT_MS);
        }
        if ty == "sg_asset" {
            return CaptureRouteDecision::new(SgAsset, SG_ASSET_TIMEOUT_MS);
        }
        if ty == "wisedu" {
            return CaptureRouteDecision::new(Wisedu, DEFAULT_TIMEOUT_MS);
        }
        if ty == "neu" {
            return CaptureRouteDecision::new(Neu, DEFAULT_TIMEOUT_MS);
        }
        if ty == "seu" {
            return CaptureRouteDecision::new(Seu, DEFAULT_TIMEOUT_MS);
        }
        if ty == "nuit" {
            return CaptureRouteDecision::new(Nuit, DEFAULT_TIMEOUT_MS);
        }
        if ty == "kust" {
            return CaptureRouteDecision::new(Kust, DEFAULT_TIMEOUT_MS);
        }
        if ty == "yethan" {
            return CaptureRouteDecision::new(Yethan, DEFAULT_TIMEOUT_MS);
        }
        if ty == "cqu" {
            return CaptureRouteDecision::new(Cqu, DEFAULT_TIMEOUT_MS);
        }
        if ty == "cf_new" {
            return CaptureRouteDecision::new(CfNew, DEFAULT_TIMEOUT_MS);
        }
        if ty == "whut" {
            return CaptureRouteDecision::new(Whut, DEFAULT_TIMEOUT_MS);
        }
        if ty == "chaoxing" {
            return CaptureRouteDecision::new(Chaoxing, DEFAULT_TIMEOUT_MS);
        }
        if ty == "boya_pp" {
            return CaptureRouteDecision::new(BoyaPp, DEFAULT_TIMEOUT_MS);
        }
        if ty == "qz_app" {
            return CaptureRouteDecision::new(QzApp, DEFAULT_TIMEOUT_MS);
        }
        if ty == "bjtu" {
            return CaptureRouteDecision::new(Bjtu, DEFAULT_TIMEOUT_MS);
        }
    }
    CaptureRouteDecision::new(Frame, DEFAULT_TIMEOUT_MS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(route: &CaptureRoute, timeout_ms: i64) -> CaptureRouteDecision {
        CaptureRouteDecision::new(*route, timeout_ms)
    }

    #[test]
    fn chaoxing_share_by_type() {
        assert_eq!(
            route(Some("chaoxing_share"), "https://x.example", false, ""),
            d(&CaptureRoute::ChaoxingShare, DEFAULT_TIMEOUT_MS),
        );
    }

    #[test]
    fn chaoxing_share_by_url_overrides_other_type() {
        // :613-614 的 URL 正则分支优先于后续所有 type 分支, 即使选校是
        // 已实现的其他协议, 只要当前地址是分享链接就先走分享接口。
        let url = "https://kb.chaoxing.com/curriculum/share.html?a=1";
        assert_eq!(
            route(Some("fdu"), url, false, ""),
            d(&CaptureRoute::ChaoxingShare, DEFAULT_TIMEOUT_MS),
        );
    }

    #[test]
    fn treewise_types() {
        for ty in TREEWISE_TYPES {
            assert_eq!(
                route(Some(ty), "https://x.example", false, ""),
                d(&CaptureRoute::TreewiseJson, DEFAULT_TIMEOUT_MS),
                "type={ty}",
            );
        }
    }

    #[test]
    fn paged_types_use_65s() {
        for ty in PAGED_TYPES {
            assert_eq!(
                route(Some(ty), "https://x.example", false, ""),
                d(&CaptureRoute::Paged, PAGED_OR_JSON_TIMEOUT_MS),
                "type={ty}",
            );
        }
    }

    #[test]
    fn json_school_types_use_65s() {
        for ty in JSON_SCHOOL_TYPES {
            assert_eq!(
                route(Some(ty), "https://x.example", false, ""),
                d(&CaptureRoute::JsonSchool, PAGED_OR_JSON_TIMEOUT_MS),
                "type={ty}",
            );
        }
    }

    #[test]
    fn buaa_ustc_fdu() {
        assert_eq!(
            route(Some("buaa"), "https://x.example", false, ""),
            d(&CaptureRoute::Buaa, DEFAULT_TIMEOUT_MS),
        );
        assert_eq!(
            route(Some("ustc"), "https://x.example", false, ""),
            d(&CaptureRoute::Ustc, DEFAULT_TIMEOUT_MS),
        );
        assert_eq!(
            route(Some("fdu"), "https://x.example", false, ""),
            d(&CaptureRoute::Fdu, DEFAULT_TIMEOUT_MS),
        );
    }

    #[test]
    fn school_api_types() {
        for ty in SCHOOL_API_TYPES {
            assert_eq!(
                route(Some(ty), "https://x.example", false, ""),
                d(&CaptureRoute::SchoolApi, DEFAULT_TIMEOUT_MS),
                "type={ty}",
            );
        }
    }

    #[test]
    fn sg_asset_uses_120s() {
        assert_eq!(
            route(Some("sg_asset"), "https://x.example", false, ""),
            d(&CaptureRoute::SgAsset, SG_ASSET_TIMEOUT_MS),
        );
    }

    #[test]
    fn dedicated_single_type_branches() {
        let cases: [(&str, CaptureRoute); 13] = [
            ("wisedu", CaptureRoute::Wisedu),
            ("neu", CaptureRoute::Neu),
            ("seu", CaptureRoute::Seu),
            ("nuit", CaptureRoute::Nuit),
            ("kust", CaptureRoute::Kust),
            ("yethan", CaptureRoute::Yethan),
            ("cqu", CaptureRoute::Cqu),
            ("cf_new", CaptureRoute::CfNew),
            ("whut", CaptureRoute::Whut),
            ("chaoxing", CaptureRoute::Chaoxing),
            ("boya_pp", CaptureRoute::BoyaPp),
            ("qz_app", CaptureRoute::QzApp),
            ("bjtu", CaptureRoute::Bjtu),
        ];
        for (ty, expect) in cases {
            assert_eq!(
                route(Some(ty), "https://x.example", false, ""),
                d(&expect, DEFAULT_TIMEOUT_MS),
                "type={ty}",
            );
        }
    }

    #[test]
    fn frame_fallback_when_nothing_matches() {
        assert_eq!(
            route(Some("urp"), "https://portal.example/urp/x", false, ""),
            d(&CaptureRoute::Frame, DEFAULT_TIMEOUT_MS),
        );
        assert_eq!(
            route(None, "https://portal.example/login", false, ""),
            d(&CaptureRoute::Frame, DEFAULT_TIMEOUT_MS),
        );
    }
}
