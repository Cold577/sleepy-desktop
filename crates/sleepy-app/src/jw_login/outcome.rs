//! M-071 批次 jw-outcomes（断点 F 收口）— `LoginHost::into_result` 终态结果
//! 到界面动作的纯函数映射。
//!
//! 对位 `JwImportActivity.kt`：
//! - 抓取失败 `FetchError`/解析失败 `ParseError`：对位 :291-295 `catch (e: Exception)`
//!   分支——`errorMsg` 赋值、`stage` 不跳转、不关闭窗口、停在原地给用户重试。桌面侧
//!   登录 `WebView` 随 `host.into_result()` 的调用方整体丢弃（见 `host_wiring` 模块
//!   文档），没有"原地同一窗口重试"这个台面；最贴近的落点是退回安卓同一条 `onBack`
//!   回退路径（:1275 `onBack = { stage = Stage.SelectSchool }`）——用户看完错误提示后
//!   退回选校页, 可重新选同一所学校再次尝试, 不产生比安卓多的行为。
//! - 用户关闭登录窗口 `Closed`：对位 `requestExit`/用户划走 Activity 的返回路径,
//!   同样落在选校页, 但安卓侧该路径没有产出任何 `errorMsg`, 这里也不应凭空造一条
//!   提示——静默退回。
//! - `Pending`/`Parsed` 不是本收口要处理的结局（`Parsed` 走既有断点 E 落库尾段,
//!   `Pending` 调用方不会在终态分支以外调用本函数), 返回 `None`。
//!
//! `FetchError`/`ParseError` 的文案均已在上游（`host/jw_fetch_runtime.rs`、
//! `jw_login/parsers_wiring.rs`）按安卓资源键（`jw_fetch_timeout`/`jw_fetch_failed`
//! 等）解析为成品中文串, 本函数只在 `ParseError` 分支补上安卓 :1251 同款两段拼接
//! （`jw_parse_failed` 套用 `e.message` + `jw_parse_failed_hint`), 不重新判定协议/
//! 抓取子状态（那是 `FrameCaptureStatus` 自己的职责, 本文件不复刻）。

use crate::render::strings::resolve_string;

use super::host_wiring::LoginHostResult;

/// 结局 → 界面动作。调用方（`main.rs`）只做最薄的分派, 不在这里之外重新判定。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JwLoginOutcomeAction {
    /// 弹出错误提示 + 退回选校页（对位安卓错误态停留原地给用户重试的桌面等价
    /// 落点, 见模块文档）。
    ShowErrorAndReturnToSchoolSelect { message: String },
    /// 不弹提示, 静默退回选校页（对位用户关闭登录窗口, 安卓同路径无 errorMsg
    /// 产出）。
    ReturnToSchoolSelectSilently,
}

/// 断点 F 收口主入口。`Pending`/`Parsed` 返回 `None`（前者调用方不应在终态
/// 分支调用本函数, 后者归断点 E 既有落库尾段处理, 不在本函数职责内）。
pub fn decide_jw_login_outcome_action(result: &LoginHostResult) -> Option<JwLoginOutcomeAction> {
    match result {
        // `NeedsStartDate` 同 `Parsed` 一样不是本收口处理的结局(调用方
        // 在 `consume_jw_login_result` 里先于本函数拦下, 弹
        // `jw_shsmu_start_date` 对话, 不落本函数的两种动作)。
        LoginHostResult::Pending
        | LoginHostResult::Parsed(_)
        | LoginHostResult::NeedsStartDate { .. } => None,
        LoginHostResult::FetchError(hint) => {
            Some(JwLoginOutcomeAction::ShowErrorAndReturnToSchoolSelect {
                message: hint.clone(),
            })
        }
        LoginHostResult::ParseError(err) => {
            Some(JwLoginOutcomeAction::ShowErrorAndReturnToSchoolSelect {
                message: format!(
                    "{}{}",
                    resolve_string("jw_parse_failed").replace("%1$s", &err.message),
                    resolve_string("jw_parse_failed_hint"),
                ),
            })
        }
        LoginHostResult::Closed => Some(JwLoginOutcomeAction::ReturnToSchoolSelectSilently),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jw_login::capture_bridge::CaptureBridgeError;

    #[test]
    fn pending_has_no_outcome_action() {
        assert_eq!(
            decide_jw_login_outcome_action(&LoginHostResult::Pending),
            None
        );
    }

    #[test]
    fn parsed_has_no_outcome_action() {
        // Parsed 归断点 E 既有落库尾段, 本函数不应对它产出任何动作。
        let capture = crate::jw_login::capture_bridge::ParsedCapture {
            courses: Vec::new(),
            attempts: Vec::new(),
            school: sleepy_jw::catalog::School::default(),
            start_date: String::new(),
            snackbars: Vec::new(),
            protocol_type: String::new(),
            raw_source: String::new(),
            captured_periods: Vec::new(),
            dated_origin: None,
        };
        assert_eq!(
            decide_jw_login_outcome_action(&LoginHostResult::Parsed(Box::new(capture))),
            None
        );
    }

    #[test]
    fn fetch_error_shows_its_hint_and_returns_to_school_select() {
        let result = LoginHostResult::FetchError("课表读取超时，请重试".to_string());
        assert_eq!(
            decide_jw_login_outcome_action(&result),
            Some(JwLoginOutcomeAction::ShowErrorAndReturnToSchoolSelect {
                message: "课表读取超时，请重试".to_string(),
            })
        );
    }

    #[test]
    fn parse_error_wraps_message_with_jw_parse_failed_template_and_hint() {
        let err = CaptureBridgeError {
            message: "解析异常: boom".to_string(),
            attempts: Vec::new(),
        };
        let action = decide_jw_login_outcome_action(&LoginHostResult::ParseError(err));
        let expected = format!(
            "{}{}",
            resolve_string("jw_parse_failed").replace("%1$s", "解析异常: boom"),
            resolve_string("jw_parse_failed_hint"),
        );
        assert_eq!(
            action,
            Some(JwLoginOutcomeAction::ShowErrorAndReturnToSchoolSelect { message: expected })
        );
    }

    #[test]
    fn closed_returns_to_school_select_silently_without_any_message() {
        assert_eq!(
            decide_jw_login_outcome_action(&LoginHostResult::Closed),
            Some(JwLoginOutcomeAction::ReturnToSchoolSelectSilently)
        );
    }
}
