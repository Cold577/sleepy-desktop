//! M-071 批次 3 — jw_login 目录下的宿主登录接线壳 `LoginHost`(断点 C)。
//!
//! 归集登录网页窗口句柄(wry `WebView`/`WebContext`)、事件队列(`shell.rs`
//! 的 `LoginShellEvent` sink)、命令通道(`LoginShellCommand`)、会话对象
//! (`host::jw_fetch_session::JwFetchSession`, 批次 C 产物)到一个结构里,
//! 对外只暴露三个驱动入口(`open`/`pump`/`close`)与一个结果查询
//! (`result`)。`main.rs` 只新增 `Option<LoginHost<...>>` 一个字段, 每帧
//! 调用一次 `pump`, 在已有教务登录入口处调用 `open`——入口本身的接线
//! (选校页 → 本结构) 留给后续批次(断点 A/B 尚未落地), `open` 先以公开
//! 方法形式存在, 本批不新增任何调用点。
//!
//! 测试策略: `open`(真实窗口创建)与 `shell.rs::open_login_webview` 同样
//! "测试禁调用"(本机 GUI 固件 panic, 真机/CI desktop-2 矩阵冒烟); 其余全部
//! 编排(事件分流 → 会话 → 断点 D 胶水 → 结果落位 → 关闭收口)经
//! `new_without_window` + 假事件 + 假时钟单测, 不依赖任何真实 WebView。
//!
//! 各结束分支对位安卓 `JwImportActivity`:
//! - 成功(`WiseduOutcome::Captured` 经批次 4 `capture_bridge` 判定+解析
//!   均通过且课程非空): 对位 :1152 `parseHtml` 成功 → 产物挂 `Parsed`, 落库
//!   尾段(断点 E) 未接线, 调用方从 `result()` 读取即可, 本结构不再往下走。
//! - 抓取失败(`WiseduOutcome::Error`, 含超时/页面错误/`ok=false`)、抓取成功
//!   但协议判定/解析失败(批次 4 `CaptureBridgeError`)、解析成功但课程数为零
//!   (对位 :1150 `courses.isEmpty()` 分支): 三者统一对位安卓 :291-295
//!   `catch` 分支与 :1150-1163 空学期分支——`errorMsg` 赋值、`stage` 不跳转,
//!   登录网页与会话原样保留, 用户关闭错误提示后按钮恢复可点、能再次发起
//!   抓取(jw-login-retry 批次订正: 此前 `main.rs` 一拿到终态就 `into_result`
//!   整体丢弃 `host`, 销毁了登录窗, 与安卓"停在原地重试"不符——现由调用方
//!   经 `LoginHost::take_retryable_error` 只取走错误文案并把内部结果重置回
//!   `Pending`, `webview`/`session` 全须保留)。落 `FetchError`/`ParseError`/
//!   `EmptyCourses` 三个终态变体供该方法识别, 变体本身仍不关闭窗口。
//! - 用户关闭登录窗口(对位 `requestExit`/用户划走 Activity): `close()`
//!   在会话仍 `Pending` 时落 `Closed`; 若此刻已经拿到终态结果(`Parsed`/
//!   `FetchError`/`ParseError`), 保留不覆盖——用户在看到结果后关闭窗口
//!   不应丢弃刚产出的数据, 这是安卓侧不存在的桌面特有收尾, 但不产生
//!   "比安卓多的行为": 安卓侧结果产出后由状态机驱动的后续 UI 本来就不再
//!   依赖 Activity 是否关闭。

use std::sync::atomic::AtomicU32;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use wry::raw_window_handle::HasWindowHandle;
use wry::{WebContext, WebView};

use crate::host::jw_capture_dispatch;
use crate::host::jw_fetch_runtime::JwFetchRuntime;
use crate::host::jw_fetch_session::{JwFetchSession, JwFetchSessionAction};
use crate::jw_login::capture_bridge::{bridge_capture, CaptureBridgeError, ParsedCapture};
use crate::jw_login::outcome::retryable_error_message;
use crate::jw_login::runtime::{NavigationUrlState, ViewportTimer};
use crate::jw_login::shell::{
    drain_login_shell_commands, open_login_webview, request_frame_capture, LoginCaptureState,
    LoginShellCommand, LoginShellConfig, LoginShellEvent,
};
use sleepy_jw::catalog::School;

/// 生产时钟: 系统时间毫秒 (测试一律传假时钟, 本函数只服务 `open` 生产路径)。
pub fn system_now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// 结果查询槽位 (对位安卓 `onHtmlCaptured` 之后"已取得结果"这一步——断点
/// E 落库尾段未接线前, 调用方从这里读结果, 回复里写明差哪一环)。
#[derive(Debug, Clone, PartialEq)]
pub enum LoginHostResult {
    /// 会话仍在进行 (未登录完成/未超时/未关闭)。
    Pending,
    /// 抓取 + 协议判定 + 解析均成功 (断点 D 落地产物)。
    Parsed(Box<ParsedCapture>),
    /// 抓取失败 (超时/页面错误/桥回传 `ok=false`, 对位安卓 :291-295 `catch`
    /// 的抓取子因)。
    FetchError(String),
    /// 抓取成功但协议判定或解析失败 (同上 `catch` 分支, 解析子因)。
    ParseError(CaptureBridgeError),
    /// 解析成功但课程数为零 (对位安卓 :1150 `courses.isEmpty()` 分支,
    /// `errorMsg` 取 `jw_err_empty_semester`; 本变体不携带安卓侧 T9
    /// 诊断分类/THU 跳过计数两条更细文案, 统一落最简兜底文案, 不做比
    /// 安卓多的行为, 差异记在模块文档与批次回复里)。
    EmptyCourses,
    /// 用户关闭登录窗口 (断点 F 用户返回对位), 且会话尚未产出任何终态结果。
    Closed,
}

/// jw_login 宿主登录接线壳。`F` = `JwFetchSession` 时钟, 生产固定传
/// `system_now_millis`(函数指针, 使 `LoginHost<fn() -> i64>` 可作为
/// `main.rs` 字段的具体类型), 测试传假时钟闭包。
pub struct LoginHost<F: Fn() -> i64 + Clone> {
    events: Arc<Mutex<Vec<LoginShellEvent>>>,
    commands_tx: Sender<LoginShellCommand>,
    commands_rx: Receiver<LoginShellCommand>,
    navigation: Arc<Mutex<NavigationUrlState>>,
    generation: Arc<AtomicU32>,
    /// `cancelCapture` 取消脚本的发射口 (同一命令通道); 当前批次未暴露
    /// 调用点 (入口/超时取消的触发留给后续批次), 字段先占位, 避免
    /// `LoginCaptureState` 创建逻辑与命令通道分散到两处。
    _capture: LoginCaptureState,
    session: JwFetchSession<F>,
    webview: Option<WebView>,
    context: Option<WebContext>,
    result: LoginHostResult,
}

impl<F: Fn() -> i64 + Clone> LoginHost<F> {
    /// 装配会话对象 + 事件/命令通道 + capture 状态, 不创建任何真实窗口。
    /// 测试与 `open` 共用本构造, `open` 在此基础上再接真实 WebView。
    pub fn new_without_window(school: School, now: F) -> Self {
        let events = Arc::new(Mutex::new(Vec::new()));
        let (commands_tx, commands_rx) = channel();
        Self {
            events,
            _capture: LoginCaptureState::new(commands_tx.clone()),
            commands_tx,
            commands_rx,
            navigation: Arc::new(Mutex::new(NavigationUrlState::new(""))),
            generation: Arc::new(AtomicU32::new(0)),
            session: JwFetchSession::new(JwFetchRuntime::new(now, school)),
            webview: None,
            context: None,
            result: LoginHostResult::Pending,
        }
    }

    /// 断点 C 落地的生产入口: 装配(同 `new_without_window`)之后立即创建
    /// 真实登录网页窗口 (`shell::open_login_webview`)。**测试禁调用**
    /// (本机 GUI 固件 panic, 与 `open_login_webview` 自身同一限制)。
    pub fn open<W: HasWindowHandle>(
        parent: &W,
        mut context: WebContext,
        config: LoginShellConfig,
        school: School,
        now: F,
        timer: Arc<dyn ViewportTimer + Send + Sync>,
        sep_jar: Arc<Mutex<dyn crate::jw_login::cookies::CookieJar + Send>>,
    ) -> wry::Result<Self> {
        let mut host = Self::new_without_window(school, now);
        let webview = open_login_webview(
            parent,
            &mut context,
            &config,
            host.events.clone(),
            host.commands_tx.clone(),
            timer,
            sep_jar,
            host.navigation.clone(),
            host.generation.clone(),
        )?;
        host.context = Some(context);
        host.webview = Some(webview);
        Ok(host)
    }

    /// 每帧调用一次: 取事件交给会话层(`JwFetchSession::on_shell_event`),
    /// 推进计时(`tick`), 把待注入脚本经命令通道回灌(真实 WebView 场景经
    /// `drain_login_shell_commands` 消化), 会话产出终态动作时落
    /// `result` 并停止继续消费(会话层自身在终态后 `tick`/`on_shell_event`
    /// 天然不再产出脚本, 见 `JwFetchSession` 文档)。
    pub fn pump(&mut self) {
        if !matches!(self.result, LoginHostResult::Pending) {
            return;
        }
        let drained: Vec<LoginShellEvent> = {
            let mut sink = self.events.lock().unwrap();
            sink.drain(..).collect()
        };
        let mut scripts = Vec::new();
        for event in &drained {
            if let LoginShellEvent::UrlChanged(url) | LoginShellEvent::PageFinished(url) = event {
                if let Ok(mut nav) = self.navigation.lock() {
                    nav.on_page_finished(Some(url.as_str()));
                }
            }
            let effect = self.session.on_shell_event(event);
            scripts.extend(effect.scripts);
            self.apply_action(effect.action);
        }
        let tick_effect = self.session.tick();
        scripts.extend(tick_effect.scripts);
        self.apply_action(tick_effect.action);
        for js in &scripts {
            let _ = self
                .commands_tx
                .send(LoginShellCommand::EvaluateScript(js.clone()));
        }
        if let Some(webview) = &self.webview {
            let _ = drain_login_shell_commands(&self.commands_rx, webview);
        }
    }

    fn apply_action(&mut self, action: JwFetchSessionAction) {
        match action {
            JwFetchSessionAction::None => {}
            JwFetchSessionAction::Captured(capture) => {
                let current_url = self
                    .navigation
                    .lock()
                    .map(|n| n.last_url().to_string())
                    .unwrap_or_default();
                self.result = match bridge_capture(&capture, &current_url) {
                    Ok(parsed) if parsed.courses.is_empty() => LoginHostResult::EmptyCourses,
                    Ok(parsed) => LoginHostResult::Parsed(Box::new(parsed)),
                    Err(err) => LoginHostResult::ParseError(err),
                };
            }
            JwFetchSessionAction::Error(err) => {
                self.result = LoginHostResult::FetchError(err.hint.clone());
            }
        }
    }

    /// onCapturePage(:601-833) 判定链入口对位("导入此页"点击接线落点)。
    /// 先经 `jw_capture_dispatch::dispatch_capture` 路由(`jw_capture_router`
    /// 的纯判定 + 桌面脚本落地情况二次过滤), 桌面已有静态脚本模板的分支
    /// (ChaoxingShare/Neu)走 `JwFetchRuntime::evaluate_fetch_with_timeout`
    /// 注入脚本, 经既有命令通道排队 evaluate; 其余分支(含 sg_asset, 见
    /// `jw_capture_dispatch` 模块头注记的已知缺口)落回既有 Frame 抓取
    /// (`shell::request_frame_capture`), 不编造脚本、不产生比安卓多的
    /// 行为。`capture_id` 由调用方生成(对位安卓 `UUID.randomUUID()`,
    /// 仅 sg_asset 分支消费, 本批两个已接线分支均不走该参数)。
    ///
    /// Script 分支不碰真实 WebView, 可在 `new_without_window` 场景下
    /// 单测; Frame 分支内部调用 `request_frame_capture`, 无窗口时原样
    /// 跳过(与 `pump` 对真实窗口的依赖一致, 测试不应触发该分支)。
    pub fn request_capture(&mut self, capture_id: &str) -> wry::Result<()> {
        let school = self.session.runtime().school().clone();
        let current_url = self.session.runtime().current_url().to_string();
        match jw_capture_dispatch::dispatch_capture(
            school.ty.as_deref(),
            &current_url,
            school.enable_fetch,
            &school.url,
        ) {
            jw_capture_dispatch::CaptureDispatch::Script { js, timeout_ms } => {
                let script = self
                    .session
                    .runtime_mut()
                    .evaluate_fetch_with_timeout(js, timeout_ms, capture_id, false);
                let _ = self
                    .commands_tx
                    .send(LoginShellCommand::EvaluateScript(script));
                Ok(())
            }
            jw_capture_dispatch::CaptureDispatch::Frame => {
                let Some(webview) = &self.webview else {
                    return Ok(());
                };
                request_frame_capture(webview, school.ty.as_deref(), self.events.clone())
            }
        }
    }

    /// 关闭登录窗口 (对位用户返回/划走登录页)。真实 `WebView` 交给 drop
    /// 析构销毁 (wry 语义); 仍 `Pending` 时落 `Closed`, 已有终态结果保留
    /// 不覆盖 (见模块文档末段)。
    pub fn close(&mut self) {
        if matches!(self.result, LoginHostResult::Pending) {
            self.result = LoginHostResult::Closed;
        }
        self.webview = None;
        self.context = None;
    }

    pub fn result(&self) -> &LoginHostResult {
        &self.result
    }

    /// jw-login-retry 批次新增: 把 `FetchError`/`ParseError`/`EmptyCourses`
    /// 三类可重试终态的错误文案取走, 并把内部结果重置回 `Pending`——
    /// `webview`/`session`/事件与命令通道全部原样保留, 不消费 `self`,
    /// 调用方据此保持登录窗继续打开, 弹错误提示后允许用户再次点击发起
    /// 抓取(对位安卓 :291-295 `catch`/:1150 空学期分支只设 `errorMsg`、
    /// `stage` 原地不跳转的行为)。`Pending`/`Parsed`/`Closed` 三者不在本
    /// 方法职责内, 原样返回 `None`、不改动 `self.result`(`Parsed`/`Closed`
    /// 仍由调用方经 `into_result` 整体取走收口)。
    pub fn take_retryable_error(&mut self) -> Option<String> {
        let message = retryable_error_message(&self.result)?;
        self.result = LoginHostResult::Pending;
        Some(message)
    }

    /// M-071 批次 0: 「导入此页」按钮去重闸查询面——对位
    /// `JwFetchBudget.captureId`(安卓侧同一字段, 非空即“仍在等一次抓取
    /// 结果”), 取自 `JwFetchRuntime::budget().capture_id()`, 不新增状态,
    /// 只是把已有字段暴露成布尔查询给绘制层用。
    pub fn is_capturing(&self) -> bool {
        self.session.runtime().budget().capture_id().is_some()
    }

    /// 断点 E: 取走终态结果, 宿主随之整体丢弃(登录 `WebView` 随 Drop 关闭,
    /// 对位安卓解析成功/失败/超时后关掉 `JwWebViewLoginScreen`)。调用方应先
    /// 用 `result()` 判定非 `Pending` 再调用本方法, 本方法不做该判定。
    pub fn into_result(self) -> LoginHostResult {
        self.result
    }

    /// 测试专用事件注入口: 模拟真实 WebView 的 handler/ipc 把一条
    /// `LoginShellEvent` push 进事件 sink, 供下一次 `pump` 消费——假窗口
    /// 场景下没有真实 `with_ipc_handler` 等回调, 测试借本方法等价驱动。
    #[cfg(test)]
    fn push_event_for_test(&self, event: LoginShellEvent) {
        self.events.lock().unwrap().push(event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jw_login::shell::LoginShellEvent;
    use crate::render::strings::resolve_string;
    use std::cell::Cell;
    use std::rc::Rc;

    fn fake_school() -> School {
        School {
            url: "https://jw.example.edu.cn/".to_string(),
            ..School::default()
        }
    }

    fn fake_clock(now: Rc<Cell<i64>>) -> impl Fn() -> i64 + Clone {
        move || now.get()
    }

    fn wisedu_captured_json(capture_id: &str, ty_hint: &str) -> String {
        let _ = ty_hint;
        format!(
            r#"{{"ok":true,"captureId":"{capture_id}","data":"<html><body>jsxsd</body></html>","periods":[]}}"#
        )
    }

    #[test]
    fn host_starts_pending_with_no_window() {
        let host = LoginHost::new_without_window(fake_school(), || 0);
        assert_eq!(*host.result(), LoginHostResult::Pending);
    }

    /// request_capture Script 分支(ChaoxingShare/Neu 桌面已有静态脚本)
    /// 不碰真实 WebView: 分派结果经命令通道排队为 EvaluateScript, `pump`
    /// 无真实 WebView 时原样 drain 丢弃(本测试只断言排队不 panic、不误
    /// 落终态结果——该分支不产出 `WiseduResult`/`Error`, 结果仍是
    /// `Pending`, 直到桥回传)。
    #[test]
    fn request_capture_neu_queues_script_without_window() {
        let mut school = fake_school();
        school.ty = Some("neu".to_string());
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-1")
            .expect("no real webview involved");
        assert_eq!(*host.result(), LoginHostResult::Pending);
    }

    /// request_capture Frame 分支(桌面无对应脚本, 例如 sg_asset)
    /// 在无真实窗口场景下原样跳过, 不 panic、不误落终态结果。
    #[test]
    fn request_capture_falls_back_to_frame_without_window() {
        let mut school = fake_school();
        school.ty = Some("sg_asset".to_string());
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-1")
            .expect("no-window frame fallback is a no-op");
        assert_eq!(*host.result(), LoginHostResult::Pending);
    }

    #[test]
    fn pump_before_any_fetch_request_is_noop() {
        let mut host = LoginHost::new_without_window(fake_school(), || 0);
        host.pump();
        assert_eq!(*host.result(), LoginHostResult::Pending);
    }

    #[test]
    fn captured_wisedu_result_flows_through_capture_bridge_into_parsed_or_parse_error() {
        let mut host = LoginHost::new_without_window(fake_school(), || 0);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-1", false);
        host.push_event_for_test(LoginShellEvent::WiseduResult(wisedu_captured_json(
            "cap-1", "qz",
        )));
        host.pump();
        // school.ty 未设置, HTML 也不含任何已知特征 → 协议判定失败,
        // 落 ParseError, 不是本文件瞎猜出来的 Parsed (断点 D 的"不做比
        // 安卓多的行为"锁)。
        assert!(matches!(host.result(), LoginHostResult::ParseError(_)));
    }

    #[test]
    fn captured_wisedu_result_with_known_protocol_hint_produces_parsed_or_parse_error_not_pending()
    {
        let mut host = LoginHost::new_without_window(
            School {
                url: "https://jw.example.edu.cn/jsxsd/".to_string(),
                ty: Some("qz".to_string()),
                ..School::default()
            },
            || 0,
        );
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-1", false);
        host.push_event_for_test(LoginShellEvent::WiseduResult(wisedu_captured_json(
            "cap-1", "qz",
        )));
        host.pump();
        // 协议已判定为 qz, 但最小 HTML 没有真实课表结构 → parse_html_static
        // 自身应报错 (ParseError), 不会停在 Pending 上一步不前。
        assert!(!matches!(host.result(), LoginHostResult::Pending));
    }

    #[test]
    fn fetch_error_from_session_surfaces_as_fetch_error_result() {
        let now = Rc::new(Cell::new(0_i64));
        let clock = fake_clock(now.clone());
        let mut host = LoginHost::new_without_window(fake_school(), clock);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 1000, "cap-1", false);
        now.set(5000);
        host.pump();
        assert!(matches!(host.result(), LoginHostResult::FetchError(_)));
    }

    #[test]
    fn close_without_result_marks_closed() {
        let mut host = LoginHost::new_without_window(fake_school(), || 0);
        host.close();
        assert_eq!(*host.result(), LoginHostResult::Closed);
    }

    #[test]
    fn close_after_fetch_error_keeps_the_error_not_closed() {
        let now = Rc::new(Cell::new(0_i64));
        let clock = fake_clock(now.clone());
        let mut host = LoginHost::new_without_window(fake_school(), clock);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 1000, "cap-1", false);
        now.set(5000);
        host.pump();
        host.close();
        assert!(matches!(host.result(), LoginHostResult::FetchError(_)));
    }

    /// M-071 批次 0 契约(要做三): 用一份整帧抓取结果样本, 从「点击式」
    /// `WiseduResult` 桥事件一路走到"课程入库"前一步——`ParseResult.courses`
    /// 是 `dispatch_preview_outcome` 落库前直接消费的字段, 非空即证明链路
    /// 从桥事件到可入库课程全程打通(不新造测试基础设施, 复用既有
    /// `push_event_for_test`/`pump` 无窗口路径, 解析样本沿用
    /// `jw_login_parse_html_static.rs` 已核实的 `cnu` 声明式最小样本, 非
    /// 本文件新编)。
    #[test]
    fn capture_id_dedup_gate_matches_button_disabled_state() {
        let mut school = fake_school();
        school.ty = Some("cnu".to_string());
        let mut host = LoginHost::new_without_window(school, || 0);
        assert!(!host.is_capturing(), "未发起抓取前不应处于抓取中");
        host.request_capture("cap-dedup")
            .expect("无窗口 Frame 兜底分支不应报错");
        // cnu 协议桌面无专用脚本模板, 落 Frame 分支(无真实 WebView 时为
        // no-op, 不进入 Script 分支/不 begin budget)——这与「导入此页」
        // 按钮在真实窗口下的行为一致: 没有静态脚本的协议点击后由通用
        // frame 抓取接管, `is_capturing()` 查询面只覆盖 Script 分支的
        // `budget().capture_id()`, Frame 分支的"进行中"状态由
        // `request_frame_capture` 自身在真实 WebView 场景维护, 不在本批
        // 范围(见 jw_capture_dispatch 模块头已记档的既有缺口)。
        assert!(!host.is_capturing());
    }

    #[test]
    fn script_dispatch_marks_is_capturing_until_result_arrives() {
        let mut school = fake_school();
        school.ty = Some("neu".to_string());
        let mut host = LoginHost::new_without_window(school, || 0);
        assert!(!host.is_capturing());
        host.request_capture("cap-neu")
            .expect("neu 桌面已有静态脚本, Script 分支无窗口不报错");
        assert!(
            host.is_capturing(),
            "Script 分支已 begin budget, 绘制层应据此置灰按钮"
        );
        host.push_event_for_test(LoginShellEvent::WiseduResult(wisedu_captured_json(
            "cap-neu", "neu",
        )));
        host.pump();
        assert!(
            !host.is_capturing(),
            "桥回传过门后预算应终结, 按钮应恢复可点"
        );
    }

    #[test]
    fn wisedu_result_bridge_reaches_insertable_courses() {
        let html = r#"<table><tbody><tr><td>节次</td><td><div class='curriculum-item'><div><span>课程甲</span></div><div>张</div><div>1-2周[1-2节]</div><div>A</div></div></td><td></td><td></td><td></td><td></td><td></td><td></td></tr></tbody></table>"#;
        let mut school = fake_school();
        school.ty = Some("cnu".to_string());
        let mut host = LoginHost::new_without_window(school, || 0);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-cnu", false);
        let wisedu_json = serde_json::json!({
            "ok": true,
            "captureId": "cap-cnu",
            "data": html,
            "periods": [],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(wisedu_json));
        host.pump();
        let capture = match host.into_result() {
            LoginHostResult::Parsed(capture) => *capture,
            other => panic!("应解析成功, 实际 {other:?}"),
        };
        let outcome =
            crate::screens::import::preview_chain::build_import_preview_from_capture(capture);
        match outcome {
            crate::screens::import::preview_chain::PreviewOutcome::Parsed(result) => {
                assert!(!result.courses.is_empty(), "样本应解析出至少一门课");
            }
            other => panic!("应产出 Parsed 预览(可入库), 实际 {other:?}"),
        }
    }

    #[test]
    fn pump_after_terminal_result_does_not_reset_to_pending() {
        let mut host = LoginHost::new_without_window(fake_school(), || 0);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-1", false);
        host.push_event_for_test(LoginShellEvent::WiseduResult(wisedu_captured_json(
            "cap-1", "qz",
        )));
        host.pump();
        let after_first = host.result().clone();
        assert!(!matches!(after_first, LoginHostResult::Pending));
        // 再 pump 一次(没有新事件), 结果不应回退或变化。
        host.pump();
        assert_eq!(*host.result(), after_first);
    }

    /// jw-login-retry 批次(要做一): 抓取超时(`FetchError`)对位安卓
    /// :291-295 `catch` 分支——`take_retryable_error` 只取文案, 内部结果
    /// 回退 `Pending`, 预算早已随 `cancel_capture` 清空
    /// (`jw_fetch_runtime::tick` 既有行为), 用户应能立即发起新一轮抓取,
    /// 而不是像订正前那样被 `main.rs` 的 `into_result` 整体丢弃宿主。
    #[test]
    fn fetch_error_can_be_retried_without_dropping_the_host() {
        let now = Rc::new(Cell::new(0_i64));
        let clock = fake_clock(now.clone());
        let mut school = fake_school();
        school.ty = Some("neu".to_string());
        let mut host = LoginHost::new_without_window(school, clock);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 1000, "cap-1", false);
        now.set(5000);
        host.pump();
        assert!(matches!(host.result(), LoginHostResult::FetchError(_)));
        let message = host.take_retryable_error();
        assert!(message.is_some(), "超时文案应被取走供绘制层弹窗");
        assert_eq!(
            *host.result(),
            LoginHostResult::Pending,
            "内部结果应回退 Pending 以便继续 pump"
        );
        assert!(!host.is_capturing(), "超时已清预算, 按钮应早已恢复可点");
        host.request_capture("cap-2")
            .expect("neu 桌面已有静态脚本, 重试请求不应报错");
        assert!(host.is_capturing(), "重新点击应能发起新一轮抓取");
    }

    /// jw-login-retry 批次(要做一, 协议/解析失败支线): `ParseError`
    /// 同样走 `take_retryable_error`, 文案沿用既有 `jw_parse_failed` +
    /// `jw_parse_failed_hint` 两段拼接(对位 :1251), 不比安卓多退回选校页。
    #[test]
    fn parse_error_can_be_retried_without_dropping_the_host() {
        let mut host = LoginHost::new_without_window(fake_school(), || 0);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-1", false);
        // school.ty 未设置, html 不含任何已知特征 → 协议判定失败 → ParseError。
        host.push_event_for_test(LoginShellEvent::WiseduResult(wisedu_captured_json(
            "cap-1", "qz",
        )));
        host.pump();
        assert!(matches!(host.result(), LoginHostResult::ParseError(_)));
        let message = host.take_retryable_error().expect("解析失败文案应被取走");
        assert!(
            message.contains(&resolve_string("jw_parse_failed_hint")),
            "文案应包含安卓 :1251 同款提示段"
        );
        assert_eq!(*host.result(), LoginHostResult::Pending);
    }

    /// jw-login-retry 批次(要做二): 解析成功但课程数为零, 对位安卓 :1150
    /// `courses.isEmpty()` 分支——落 `EmptyCourses`, 同样可经
    /// `take_retryable_error` 取走 `jw_err_empty_semester` 兜底文案并重试,
    /// 不像订正前那样被当成 `Parsed` 直接送进确认页。
    #[test]
    fn empty_courses_is_detected_and_retryable() {
        let mut school = fake_school();
        school.ty = Some("cnu".to_string());
        let mut host = LoginHost::new_without_window(school, || 0);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-empty", false);
        let wisedu_json = serde_json::json!({
            "ok": true,
            "captureId": "cap-empty",
            "data": "<html><body>没有任何课程表格</body></html>",
            "periods": [],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(wisedu_json));
        host.pump();
        assert_eq!(*host.result(), LoginHostResult::EmptyCourses);
        assert_eq!(
            host.take_retryable_error(),
            Some(resolve_string("jw_err_empty_semester"))
        );
        assert_eq!(*host.result(), LoginHostResult::Pending);
    }

    /// jw-login-retry 批次: `Parsed`/`Closed` 两条既有收口路径不受
    /// `take_retryable_error` 影响——不是可重试结局, 原样返回 `None`,
    /// 内部结果不被重置, 仍由 `main.rs` 经 `into_result` 整体取走。
    #[test]
    fn parsed_and_closed_are_not_retryable() {
        let mut host = LoginHost::new_without_window(fake_school(), || 0);
        host.close();
        assert_eq!(*host.result(), LoginHostResult::Closed);
        assert_eq!(host.take_retryable_error(), None);
        assert_eq!(*host.result(), LoginHostResult::Closed);

        let html = r#"<table><tbody><tr><td>节次</td><td><div class='curriculum-item'><div><span>课程甲</span></div><div>张</div><div>1-2周[1-2节]</div><div>A</div></div></td><td></td><td></td><td></td><td></td><td></td><td></td></tr></tbody></table>"#;
        let mut school = fake_school();
        school.ty = Some("cnu".to_string());
        let mut host = LoginHost::new_without_window(school, || 0);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-cnu", false);
        let wisedu_json = serde_json::json!({
            "ok": true,
            "captureId": "cap-cnu",
            "data": html,
            "periods": [],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(wisedu_json));
        host.pump();
        assert!(matches!(host.result(), LoginHostResult::Parsed(_)));
        assert_eq!(host.take_retryable_error(), None);
        assert!(matches!(host.result(), LoginHostResult::Parsed(_)));
    }

    /// jw-login-retry 批次(要做四): 整条"失败 → 宿主仍在 → 再次抓取 →
    /// 成功入库"链路——订正前 `main.rs` 在拿到第一次的 `FetchError` 后
    /// 立刻 `into_result` 整体丢弃 `host`, 第二次点击已无 `jw_login_host`
    /// 可用(字段为 `None`), 不可能发生 `request_capture` 调用更不可能
    /// 成功入库; 订正后同一个 `host` 实例上先后经历一次超时失败、一次
    /// 成功抓取, 证明 `take_retryable_error` 确实保留了会话可继续推进。
    #[test]
    fn host_survives_one_failure_then_succeeds_on_retry() {
        let now = Rc::new(Cell::new(0_i64));
        let clock = fake_clock(now.clone());
        let mut school = fake_school();
        school.ty = Some("cnu".to_string());
        let mut host = LoginHost::new_without_window(school, clock);

        // 第一次: 超时失败。
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 1000, "cap-1", false);
        now.set(5000);
        host.pump();
        assert!(matches!(host.result(), LoginHostResult::FetchError(_)));
        assert!(host.take_retryable_error().is_some());
        assert_eq!(
            *host.result(),
            LoginHostResult::Pending,
            "宿主应仍可继续推进"
        );

        // 第二次: 同一个 host 上重新发起抓取并成功。
        host.request_capture("cap-2")
            .expect("cnu 协议无专用脚本, Frame 兜底分支无窗口不报错");
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-2", false);
        let html = r#"<table><tbody><tr><td>节次</td><td><div class='curriculum-item'><div><span>课程甲</span></div><div>张</div><div>1-2周[1-2节]</div><div>A</div></div></td><td></td><td></td><td></td><td></td><td></td><td></td></tr></tbody></table>"#;
        let wisedu_json = serde_json::json!({
            "ok": true,
            "captureId": "cap-2",
            "data": html,
            "periods": [],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(wisedu_json));
        host.pump();
        let capture = match host.into_result() {
            LoginHostResult::Parsed(capture) => *capture,
            other => panic!("重试后应解析成功, 实际 {other:?}"),
        };
        let outcome =
            crate::screens::import::preview_chain::build_import_preview_from_capture(capture);
        match outcome {
            crate::screens::import::preview_chain::PreviewOutcome::Parsed(result) => {
                assert!(!result.courses.is_empty(), "重试成功应至少入库一门课");
            }
            other => panic!("重试后应产出 Parsed 预览(可入库), 实际 {other:?}"),
        }
    }
}
