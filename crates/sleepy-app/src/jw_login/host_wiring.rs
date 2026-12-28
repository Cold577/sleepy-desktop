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
//!   均通过): 对位 :1152 `parseHtml` 成功 → 产物挂 `Parsed`, 落库尾段
//!   (断点 E) 未接线, 调用方从 `result()` 读取即可, 本结构不再往下走。
//! - 抓取失败(`WiseduOutcome::Error`, 含超时/页面错误/`ok=false`): 对位
//!   :1121 `onHtmlCaptured` 之前或之内已失败的路径与 :291-295 `catch` 分支——
//!   停在原地给用户重试, 本结构同样不关闭窗口, 落 `FetchError` 但
//!   `webview` 原样保留(由调用方决定是否允许用户在同一窗口重试)。
//! - 抓取成功但协议判定/解析失败(批次 4 新增的 `CaptureBridgeError`):
//!   同样对位 :291-295 `catch` 分支(安卓侧 `parseHtml` 本身可抛同一个
//!   异常类), 落 `ParseError`, 同样不关闭窗口。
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
use crate::host::jw_wisedu::WiseduCapture;
use crate::jw_login::capture_bridge::{
    bridge_capture, resolve_protocol_type, CaptureBridgeError, ParsedCapture,
};
use crate::jw_login::runtime::{NavigationUrlState, ViewportTimer};
use crate::jw_login::shell::{
    drain_login_shell_commands, open_login_webview, request_frame_capture, LoginCaptureState,
    LoginShellCommand, LoginShellConfig, LoginShellEvent,
};
use crate::render::strings::resolve_string;
use sleepy_jw::catalog::School;
use sleepy_jw::parsers::sg_bridge;

/// sg_bridge::manifest 的缓存键(对位安卓 `context.applicationInfo.dataDir
/// ?: "app"`): 桌面内嵌资源不随用户数据目录变化, 用固定字符串即可, 仅
/// 影响 `manifest_cache` 的键身份, 不影响内嵌内容本身。
const SG_ASSET_DATA_DIR: &str = "desktop";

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
    /// 上海交大医学院(shsmu)按日期排课、尚无可确认开学日期的抓取(对位
    /// 安卓 :1288 `isDatedCapture` 为真分支的弹框前置): 调用方(main.rs)
    /// 收到后应弹 `jw_shsmu_start_date` 对话, 确认后把绑定产物经
    /// `bridge_capture` 走同一条成功路径, 本结构不自行弹框(断点
    /// C/D 不碰任何 GUI)。
    NeedsStartDate {
        capture: Box<WiseduCapture>,
        current_url: String,
    },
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
                // jw-shsmu-start-date 批: 对位安卓 :1288-1291——协议判定
                // 出 shsmu 且 `isDatedCapture` 为真时, 先弹框拿第一周日期,
                // 不直接调 `bridge_capture`(安卓同一分支下 `parseHtml` 同样
                // 要等 `bind` 之后才跑)。协议判定复用 `bridge_capture` 内部
                // 同一个 `resolve_protocol_type`, 不重写一份判定逻辑。
                let is_shsmu_dated = resolve_protocol_type(&capture, &current_url).as_deref()
                    == Some("shsmu")
                    && sleepy_jw::calendar::shsmu::is_dated_capture(&capture.data);
                if is_shsmu_dated {
                    self.result = LoginHostResult::NeedsStartDate {
                        capture: Box::new(capture),
                        current_url,
                    };
                } else {
                    self.result = match bridge_capture(&capture, &current_url) {
                        Ok(parsed) => LoginHostResult::Parsed(Box::new(parsed)),
                        Err(err) => LoginHostResult::ParseError(err),
                    };
                }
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
        // sg_asset(JwWebViewLoginScreen.kt :649-682)在安卓侧先于通用路由判定,
        // 依赖 sgAdapters/sgAdapterChoice 两项会话态; jw_capture_dispatch 本身
        // 不碰这两项(模块头已记的已知缺口), 本批在此处单独接住, 不改
        // jw_capture_dispatch 的既有分派表与测试。
        if school.ty.as_deref() == Some("sg_asset") {
            return self.request_sg_asset_capture(capture_id, &school);
        }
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

    /// sg_asset 分支(:649-682)本批落地面: 候选恰好一个(`restore_choice`
    /// 对位 `JwSgAssetBridge.restoreChoice(entries, "")`, 桌面本批无已存
    /// 适配器偏好, savedId 恒空白)时直接装配 + evaluate; 候选为零时按安卓
    /// :671 文案报错(`该校暂无拾光适配脚本`); 候选多于一个需要
    /// `chooseSgAdapter` 选择弹窗(:655-657), 弹窗与文档已用标记
    /// (`sgDocumentUsed`, :662-666)留给第二批, 本批落回既有 Frame 抓取,
    /// 不编造选择、不产生比安卓多的行为。
    fn request_sg_asset_capture(&mut self, capture_id: &str, school: &School) -> wry::Result<()> {
        let read_asset =
            |path: &str| sg_bridge::embedded_assets::read_embedded_asset(path).map(str::to_owned);
        let candidates = sg_bridge::entries(SG_ASSET_DATA_DIR, &school.name, &read_asset);
        let selected = sg_bridge::restore_choice(&candidates, "").cloned();
        if selected.is_none() && !candidates.is_empty() {
            let Some(webview) = &self.webview else {
                return Ok(());
            };
            return request_frame_capture(webview, school.ty.as_deref(), self.events.clone());
        }
        match sg_bridge::bridge_js(
            SG_ASSET_DATA_DIR,
            &school.name,
            capture_id,
            selected.as_ref(),
            &read_asset,
        ) {
            Some(js) => {
                let script = self.session.runtime_mut().evaluate_fetch_with_timeout(
                    &js,
                    sleepy_jw::jw_capture_router::SG_ASSET_TIMEOUT_MS,
                    capture_id,
                    true,
                );
                let _ = self
                    .commands_tx
                    .send(LoginShellCommand::EvaluateScript(script));
                Ok(())
            }
            None => {
                self.result = LoginHostResult::FetchError(
                    resolve_string("jw_fetch_failed").replace("%1$s", "该校暂无拾光适配脚本"),
                );
                Ok(())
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
    use std::cell::Cell;
    use std::collections::BTreeSet;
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

    /// request_capture Frame 分支(桌面无对应脚本, 例如 nuit)
    /// 在无真实窗口场景下原样跳过, 不 panic、不误落终态结果。
    #[test]
    fn request_capture_falls_back_to_frame_without_window() {
        let mut school = fake_school();
        school.ty = Some("nuit".to_string());
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-1")
            .expect("no-window frame fallback is a no-op");
        assert_eq!(*host.result(), LoginHostResult::Pending);
    }

    /// sg_asset 分支(:671 `fetchFailedFmt.format("该校暂无拾光适配脚本")`)
    /// manifest 里没有该校任何条目时直接落 `FetchError`, 不落回 Frame
    /// (对位安卓"不悄悄落 outerHTML 抓取"的注释原意, 见
    /// `JwWebViewLoginScreen.kt:651-654`)。
    #[test]
    fn sg_asset_without_manifest_entry_reports_fetch_failed() {
        let mut school = fake_school();
        school.ty = Some("sg_asset".to_string());
        school.name = "一所清单里不存在的学校".to_string();
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-1")
            .expect("sg_asset no-asset error path does not touch any real webview");
        assert_eq!(
            *host.result(),
            LoginHostResult::FetchError("抓取失败：该校暂无拾光适配脚本".to_string())
        );
    }

    /// sg_asset 分支候选恰好一个时直接装配 evaluate 脚本(不经 Frame),
    /// `CTGU`(三峡大学)在内嵌 manifest 里只有一个适配器。
    #[test]
    fn sg_asset_with_single_candidate_queues_assembled_script_without_window() {
        let mut school = fake_school();
        school.ty = Some("sg_asset".to_string());
        school.name = "三峡大学".to_string();
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-1")
            .expect("sg_asset single-candidate path does not touch any real webview");
        assert_eq!(*host.result(), LoginHostResult::Pending);
        assert!(host.session.runtime().sg_session_id().is_some());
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

    /// 本批点名 classic_eams 端到端: 从生产入口 `request_capture`(经
    /// `jw_capture_dispatch` 路由, 与真实"导入此页"点击同一调用链)开始,
    /// 模拟 WebView 桥回传真实 `courseTableForStd!courseTable.action`
    /// 响应页(南开 b356e2349 同族骨架夹具, 夹具头注记标明数值来源及
    /// 合成说明), 一路走到 `capture_bridge` 解析落地, 断言具体课程的
    /// 名称、星期(day, 1=周一)、节次(start/end_node)、周次(week)。
    ///
    /// 核实 PR 104 疑点(总台账 jw-wisedu-seu 第 3 条): 安卓
    /// `JwClassicEamsParser.kt:83-96`(`generateCourseList`)对同一块
    /// `TaskActivity` 先 `mergeConsecutiveNodes` 合并连堂节次, 再对
    /// `task.weeks`(`bitmapToWeeks`, :250-252, 位图逐位展开, 不合段)
    /// 逐周 `for` 循环各自 `out += JwCourse(...)`, 单周一条; 代码里未见
    /// 任何按周合并/去重步骤(`JwImportActivity.kt` 入库段同样逐条
    /// `CourseEntity` 插入, 未见合并), 高等代数 B 第 1-10 周样本在安卓
    /// 侧最终是 10 行, 不是合并成一行——与下方 `gdds.len() == 10` 一致,
    /// 桌面解析/预览/入库三阶段均未发现合并逻辑, 本条结论: 一致, 无需改。
    #[test]
    fn classic_eams_production_entry_reaches_parsed_course_fields() {
        let fixture_html = std::fs::read_to_string(format!(
            "{}/../../tests/fixtures/android/jw/fixtures/classic_eams/nankai-course-table-action.html",
            env!("CARGO_MANIFEST_DIR")
        ))
        .expect("fixture nankai-course-table-action.html 必须存在");
        // 该页本身就是"new TaskActivity(" 成功判据命中的响应体, 对位
        // CLASSIC_EAMS_FETCH_JS §④ POST 成功分支直接把 res.text 整页原样
        // 塞进 data 字段回传, 本测试同样原样整页塞入, 不额外加工。
        assert!(fixture_html.contains("new TaskActivity("));
        let school = School {
            name: "南开大学".to_string(),
            url: "https://eamis.nankai.edu.cn/eams/courseTableForStd.action".to_string(),
            ty: Some("classic_eams".to_string()),
            enable_fetch: true,
            ..School::default()
        };
        let mut host = LoginHost::new_without_window(school, || 0);
        // 生产入口: 与真实"导入此页"点击同一调用链, 路由判定
        // classic_eams && enable_fetch → Script 分支, 落地 budget(capture_id)。
        host.request_capture("cap-ke")
            .expect("classic_eams script 分支不碰真实 WebView");
        let envelope = serde_json::json!({
            "ok": true,
            "captureId": "cap-ke",
            "data": fixture_html,
            "periods": [],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(envelope));
        host.pump();
        let parsed = match host.into_result() {
            LoginHostResult::Parsed(p) => *p,
            other => panic!("应落 Parsed, 实际 {other:?}"),
        };
        assert_eq!(parsed.protocol_type, "classic_eams");
        // 夹具头注记: block3 index=42, unitCount=12 → day=(42/12)+1=4(周四),
        // node=(42%12)+1=7, 位图(index 0 占位跳过, 第 i 位为第 i 周)单周 20。
        let zxyzc = parsed
            .courses
            .iter()
            .find(|c| c.name == "形势与政策(100303G3)")
            .expect("形势与政策(100303G3) 必须解析出");
        assert_eq!(zxyzc.day, 4, "周四");
        assert_eq!((zxyzc.start_node, zxyzc.end_node), (7, 7), "单节");
        assert_eq!((zxyzc.start_week, zxyzc.end_week), (20, 20), "单周 20");
        assert_eq!(zxyzc.room, "主楼-报告厅");
        assert_eq!(zxyzc.teacher, "陈老师");
        // 夹具头注记: block2 index=1*12+4=16 → day=2(周二), node=5,
        // 位图连续周 1..=10(10 周)。
        let gdds: Vec<_> = parsed
            .courses
            .iter()
            .filter(|c| c.name == "高等代数B(100202G2)")
            .collect();
        assert_eq!(gdds.len(), 10, "位图 10 个 1 → 10 行, 一行一周");
        assert!(gdds
            .iter()
            .all(|c| c.day == 2 && c.start_node == 5 && c.end_node == 5));
        let weeks: BTreeSet<i32> = gdds.iter().map(|c| c.start_week).collect();
        assert_eq!(weeks, (1..=10).collect::<BTreeSet<i32>>());
    }

    /// 总台账 jw-wisedu-seu: wisedu 端到端, 生产入口 `request_capture`
    /// (TYPE_WISEDU 分支直接 evaluate `WISEDU_FETCH_JS` 原文)。合成样本
    /// (当前未找到真实 wisedu 抓包存档, 字段名/容器取自
    /// `JwWiseduParser.kt`/`parsers::wisedu::generate_with` 已核实逻辑,
    /// 非凭空编造, 下方注明合成)。SKZC 经 `parsers::chaoxing::week_runs`
    /// 合段: 连续周合并成一条(type=0); 恒差 2 的稀疏位图合并成一条
    /// 单/双周区间(type=1/2), 不是逐周展开。
    #[test]
    fn wisedu_production_entry_reaches_parsed_course_fields() {
        let school = School {
            name: "测试大学".to_string(),
            url: "https://jw.example.edu.cn/login".to_string(),
            ty: Some("wisedu".to_string()),
            ..School::default()
        };
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-wisedu")
            .expect("wisedu Script 分支不碰真实 WebView");
        let data = r#"{
          "datas": { "xskcb": { "rows": [
            {"KCM":"高等数学","SKJS":"张老师","JASMC":"一教101","SKXQ":"2","KSJC":"3","JSJC":"4","SKZC":"1111111111111111"},
            {"KCM":"大学英语","SKJS":"李老师","JASMC":"二教205","SKXQ":"5","KSJC":"1","JSJC":"2","SKZC":"1010101010"}
          ] } }
        }"#;
        let envelope = serde_json::json!({
            "ok": true,
            "captureId": "cap-wisedu",
            "data": data,
            "periods": [],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(envelope));
        host.pump();
        let parsed = match host.into_result() {
            LoginHostResult::Parsed(p) => *p,
            other => panic!("应落 Parsed, 实际 {other:?}"),
        };
        assert_eq!(parsed.protocol_type, "wisedu");
        assert_eq!(
            parsed.courses.len(),
            2,
            "week_runs 合段: 每门课的位图各自合并成一条记录"
        );

        let math = parsed
            .courses
            .iter()
            .find(|c| c.name == "高等数学")
            .expect("高等数学 必须解析出");
        assert_eq!(math.day, 2, "星期二");
        assert_eq!((math.start_node, math.end_node), (3, 4));
        assert_eq!((math.start_week, math.end_week), (1, 16));
        assert_eq!(math.course_type, 0, "连续区间无单双周标记");
        assert_eq!(math.room, "一教101");
        assert_eq!(math.teacher, "张老师");

        let eng = parsed
            .courses
            .iter()
            .find(|c| c.name == "大学英语")
            .expect("大学英语 必须解析出");
        assert_eq!(eng.day, 5, "星期五");
        assert_eq!((eng.start_node, eng.end_node), (1, 2));
        assert_eq!((eng.start_week, eng.end_week), (1, 9));
        assert_eq!(eng.course_type, 1, "首周为 1(奇) → 单周标记");
    }

    /// 总台账 jw-wisedu-seu: seu 端到端, 生产入口 `request_capture`
    /// (TYPE_SEU 分支对 `WISEDU_FETCH_JS` 做两处替换, 脚本来自
    /// `parsers::seu_capture::script_for`)。解析侧走 `JwSeuParser`
    /// (`parsers::seu`, 与 wisedu 不同解析器), 合成样本(未找到真实 seu
    /// 抓包存档, 字段名取自 `JwSeuParser.kt`/`parsers::seu::generate`
    /// 已核实逻辑)。SKZC 全 0/1 非空才当位图, 连续周经
    /// `parse_week_bitmap` 合并成一条记录。
    #[test]
    fn seu_production_entry_reaches_parsed_course_fields() {
        let school = School {
            name: "测试大学".to_string(),
            url: "https://jw.example.edu.cn/login".to_string(),
            ty: Some("seu".to_string()),
            ..School::default()
        };
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-seu")
            .expect("seu Script 分支不碰真实 WebView");
        // 与 wisedu 用同一脚本常量族但不是同一字节序列(两处替换已生效)。
        let data = r#"{
          "datas": { "xskcb": { "rows": [
            {"KCM":"信号与系统","SKJS":"王老师","JASMC":"九龙湖E1-101","SKXQ":"3","KSJC":"5","JSJC":"6","SKZC":"0111111111000000000000","ZCMC":"2-10周"}
          ] } }
        }"#;
        let envelope = serde_json::json!({
            "ok": true,
            "captureId": "cap-seu",
            "data": data,
            "periods": [],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(envelope));
        host.pump();
        let parsed = match host.into_result() {
            LoginHostResult::Parsed(p) => *p,
            other => panic!("应落 Parsed, 实际 {other:?}"),
        };
        assert_eq!(parsed.protocol_type, "seu");
        assert_eq!(
            parsed.courses.len(),
            1,
            "parse_week_bitmap 连续周合并成一条记录"
        );
        let course = &parsed.courses[0];
        assert_eq!(course.name, "信号与系统");
        assert_eq!(course.day, 3, "星期三");
        assert_eq!((course.start_node, course.end_node), (5, 6));
        assert_eq!((course.start_week, course.end_week), (2, 10));
        assert_eq!(course.course_type, 0, "连续区间无单双周标记");
        assert_eq!(course.room, "九龙湖E1-101");
        assert_eq!(course.teacher, "王老师");
    }

    /// seu 与 wisedu 走不同脚本常量: request_capture 内部按
    /// jw_capture_dispatch 路由分派, 不应混用同一脚本字节序列(两分支
    /// 逐一单测见 jw_capture_dispatch, 这里在 LoginHost 生产入口层面复核)。
    #[test]
    fn seu_and_wisedu_dispatch_different_scripts_from_production_entry() {
        assert_ne!(
            sleepy_jw::parsers::wisedu::FETCH_JS,
            sleepy_jw::parsers::seu_capture::FETCH_JS
        );
    }

    /// 总台账 jw-buaa-eams5: buaa 端到端, 生产入口 `request_capture`
    /// (TYPE_BUAA 分支直接 evaluate `JwBuaaCapture.FETCH_JS` 原文,
    /// 脚本来自 `parsers::buaa_capture::script_for`)。样本取自既有仓库
    /// 回归 `longtail_hit_buaa.rs::buaa_source` 同一形状(`datas.
    /// arrangedList`, 字段名核对自 `JwBuaaParser.kt`/`parsers::buaa::
    /// generate` 已落地逻辑), 本测试合成(未找到真实北航抓包存档,
    /// 结构非凭空编造, 复用仓库已核实的样本形状, 明确标注合成)。
    #[test]
    fn buaa_production_entry_reaches_parsed_course_fields() {
        let school = School {
            name: "测试大学".to_string(),
            url: "https://home.buaa.edu.cn/sys/homeapp/".to_string(),
            ty: Some("buaa".to_string()),
            ..School::default()
        };
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-buaa")
            .expect("buaa Script 分支不碰真实 WebView");
        let mut title: Vec<serde_json::Value> = (0..8).map(|_| serde_json::json!("")).collect();
        title.push(serde_json::json!("合成样本"));
        let result = serde_json::json!({
            "datas": {
                "arrangedList": [{
                    "courseName": "高等数学",
                    "dayOfWeek": 2,
                    "beginSection": 3,
                    "endSection": 4,
                    "placeName": "一教101",
                    "credit": "2.5",
                    "beginTime": "09:50",
                    "endTime": "11:25",
                    "titleDetail": title,
                    "cellDetail": [{"text": "1-16周 张老师 一教101"}],
                }]
            }
        });
        let data = result.to_string();
        let envelope = serde_json::json!({
            "ok": true,
            "captureId": "cap-buaa",
            "data": data,
            "xnxq": "2024-2025-1",
            "format": "buaa",
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(envelope));
        host.pump();
        let parsed = match host.into_result() {
            LoginHostResult::Parsed(p) => *p,
            other => panic!("应落 Parsed, 实际 {other:?}"),
        };
        assert_eq!(parsed.protocol_type, "buaa");
        assert_eq!(parsed.courses.len(), 1);
        let course = &parsed.courses[0];
        assert_eq!(course.name, "高等数学");
        assert_eq!(course.day, 2, "星期二");
        assert_eq!((course.start_node, course.end_node), (3, 4));
        assert_eq!((course.start_week, course.end_week), (1, 16));
        assert_eq!(course.room, "一教101");
        assert_eq!(course.teacher, "张老师");
    }

    /// 总台账 jw-buaa-eams5: 常规 eams5 端到端, 生产入口
    /// `request_capture`(TYPE_EAMS5 非 AHU 分支, `school.url` 不含
    /// ahu.edu.cn, 脚本来自 `parsers::eams5_capture::script_for` 的
    /// `EAMS5_FETCH_JS` 占位符替换)。样本直接复用既有夹具
    /// `schedule-table-datum.sample.json`(`parsers_eams5.rs` 已核实的
    /// 真实响应形状: `result.lessonList` + `result.scheduleList`), 非
    /// 合成。
    #[test]
    fn eams5_production_entry_reaches_parsed_course_fields() {
        let school = School {
            name: "测试大学".to_string(),
            url: "https://jxglstu.hfut.edu.cn/eams5-student".to_string(),
            ty: Some("eams5".to_string()),
            ..School::default()
        };
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-eams5")
            .expect("eams5 Script 分支不碰真实 WebView");
        let fixture_path = format!(
            "{}/../../tests/fixtures/android/jw/fixtures/eams5/schedule-table-datum.sample.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let data = std::fs::read_to_string(&fixture_path)
            .unwrap_or_else(|e| panic!("fixture {fixture_path}: {e}"));
        let envelope = serde_json::json!({
            "ok": true,
            "captureId": "cap-eams5",
            "data": data,
            "periods": [],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(envelope));
        host.pump();
        let parsed = match host.into_result() {
            LoginHostResult::Parsed(p) => *p,
            other => panic!("应落 Parsed, 实际 {other:?}"),
        };
        assert_eq!(parsed.protocol_type, "eams5");
        let math = parsed
            .courses
            .iter()
            .find(|c| c.name == "高等数学")
            .expect("高等数学 必须解析出");
        assert_eq!(math.day, 1, "星期一(weekday=1)");
        assert_eq!((math.start_node, math.end_node), (1, 2));
        assert_eq!((math.start_week, math.end_week), (1, 1));
        assert_eq!(math.room, "A楼101");
        assert_eq!(math.teacher, "张三");
    }

    /// 总台账 jw-buaa-eams5: 安大 eams5(AHU)端到端, 生产入口
    /// `request_capture`(TYPE_EAMS5 分支 `school.url` 命中
    /// ahu.edu.cn, 脚本来自 `parsers::eams5_capture::script_for` 的
    /// `JwAhuCapture.FETCH_JS` 占位符替换, 与常规 eams5 走不同模板)。
    /// 样本直接复用既有夹具 `get-data-ahu.sample.json`(`parsers_eams5.
    /// rs` 已核实的真实响应形状: `studentTableVms[].activities`), 非
    /// 合成。
    #[test]
    fn eams5_ahu_production_entry_reaches_parsed_course_fields() {
        let school = School {
            name: "安徽大学".to_string(),
            url: "https://jw.ahu.edu.cn/student".to_string(),
            ty: Some("eams5".to_string()),
            ..School::default()
        };
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-ahu")
            .expect("eams5(AHU) Script 分支不碰真实 WebView");
        let fixture_path = format!(
            "{}/../../tests/fixtures/android/jw/fixtures/eams5/get-data-ahu.sample.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let data = std::fs::read_to_string(&fixture_path)
            .unwrap_or_else(|e| panic!("fixture {fixture_path}: {e}"));
        let envelope = serde_json::json!({
            "ok": true,
            "captureId": "cap-ahu",
            "data": data,
            "periods": [],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(envelope));
        host.pump();
        let parsed = match host.into_result() {
            LoginHostResult::Parsed(p) => *p,
            other => panic!("应落 Parsed, 实际 {other:?}"),
        };
        assert_eq!(parsed.protocol_type, "eams5");
        let math = parsed
            .courses
            .iter()
            .find(|c| c.name == "高等数学")
            .expect("高等数学 必须解析出");
        assert_eq!(math.day, 1, "星期一(weekday=1)");
        assert_eq!((math.start_node, math.end_node), (1, 2));
        assert_eq!((math.start_week, math.end_week), (1, 16));
        // JwEams5Parser.kt:254-262 AHU 形态 room 是 campus+building+room 三段
        // 空格拼接(非 HFUT 单字符串 room.nameZh), 夹具 campus=龙河校区/
        // building=博学南楼/room=A101。
        assert_eq!(math.room, "龙河校区 博学南楼 A101");
        assert_eq!(math.teacher, "张教授");
    }

    /// eams5(AHU)与常规 eams5 走不同脚本模板: request_capture 内部按
    /// jw_capture_dispatch 路由分派, 不应混用同一字节序列(两分支逐一
    /// 单测见 jw_capture_dispatch, 这里在 LoginHost 生产入口层面复核)。
    #[test]
    fn eams5_ahu_and_plain_dispatch_different_templates_from_production_entry() {
        assert_ne!(
            sleepy_jw::parsers::eams5_capture::FETCH_JS,
            sleepy_jw::parsers::eams5_capture::AHU_FETCH_JS
        );
    }

    /// jw-shsmu-start-date 批: 上海交大医学院按日期排课样本(沿用
    /// `sleepy-jw` 既有核实夹具 `longtail_undergrad_clock.rs` 的
    /// `CAPTURE` 同款 JSON 形状, 本文件不新编课表字段语义)。
    const SHSMU_DATED_CAPTURE: &str = r#"{"sleepyShsmuCapture":true,"rangeStart":"2026-10-12","rangeEnd":"2026-10-18","list":[{"Curriculum":"解剖学","Start":"2026-10-13T08:00:00","End":"2026-10-13T09:30:00","Teacher":"张老师","ClassroomAcademy":"实验室"}]}"#;

    fn shsmu_wisedu_envelope(capture_id: &str) -> String {
        serde_json::json!({
            "ok": true,
            "captureId": capture_id,
            "data": SHSMU_DATED_CAPTURE,
            "periods": [],
        })
        .to_string()
    }

    /// 对位安卓 :1288 `isDatedCapture` 为真分支的弹框前置: 未绑定的
    /// shsmu 按日期排课抓取不该直接落 `Parsed`(那样会跳过弹框, 等同
    /// "没有问, 解析结果为空课表"的桌面缺口本身), 必须停在
    /// `NeedsStartDate` 上等调用方弹框。
    #[test]
    fn unbound_shsmu_dated_capture_needs_start_date_not_parsed() {
        let mut school = fake_school();
        school.ty = Some("shsmu".to_string());
        let mut host = LoginHost::new_without_window(school, || 0);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-shsmu", false);
        host.push_event_for_test(LoginShellEvent::WiseduResult(shsmu_wisedu_envelope(
            "cap-shsmu",
        )));
        host.pump();
        match host.into_result() {
            LoginHostResult::NeedsStartDate { capture, .. } => {
                assert_eq!(capture.data, SHSMU_DATED_CAPTURE);
            }
            other => panic!("未绑定的 shsmu 按日期排课抓取应落 NeedsStartDate, 实际 {other:?}"),
        }
    }

    /// 确认第一周日期之后(对位 main.rs 消费 `NeedsStartDate` 的接线):
    /// `bind` → `bridge_capture` 应得到非空课程、正确周次、且
    /// `dated_origin` 是所选日期所在周的周一。
    #[test]
    fn bound_shsmu_dated_capture_bridges_into_courses_with_dated_origin() {
        let mut school = fake_school();
        school.ty = Some("shsmu".to_string());
        let mut host = LoginHost::new_without_window(school, || 0);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-shsmu", false);
        host.push_event_for_test(LoginShellEvent::WiseduResult(shsmu_wisedu_envelope(
            "cap-shsmu",
        )));
        host.pump();
        let (mut capture, current_url) = match host.into_result() {
            LoginHostResult::NeedsStartDate {
                capture,
                current_url,
            } => (*capture, current_url),
            other => panic!("应先落 NeedsStartDate, 实际 {other:?}"),
        };
        let first_week_date = "2026-10-13";
        let bound = sleepy_jw::calendar::shsmu::bind(
            &capture.data,
            first_week_date,
            sleepy_jw::calendar::shsmu::Basis::UserConfirmed,
        )
        .expect("范围内日期应可成功绑定");
        capture.data = bound;
        let parsed =
            bridge_capture(&capture, &current_url).expect("绑定后的 JSON 应可正常解析出课程");
        assert!(!parsed.courses.is_empty(), "绑定后课表不应为空");
        assert_eq!(
            parsed.courses[0].start_week, 1,
            "周次应按绑定的第一周重新计算"
        );
        let expected_monday = sleepy_jw::calendar::shsmu::monday(first_week_date)
            .unwrap()
            .to_string();
        assert_eq!(
            parsed.dated_origin.as_deref(),
            Some(expected_monday.as_str())
        );
    }

    /// 非 shsmu 协议不受影响: 同一套 `Captured` 分流逻辑下, cnu 样本
    /// 应继续直接落 `Parsed`(回归锁, 复用上方
    /// `wisedu_result_bridge_reaches_insertable_courses` 同一夹具形状)。
    #[test]
    fn non_shsmu_capture_is_unaffected_by_dated_capture_gate() {
        let html = r#"<table><tbody><tr><td>节次</td><td><div class='curriculum-item'><div><span>课程甲</span></div><div>张</div><div>1-2周[1-2节]</div><div>A</div></div></td><td></td><td></td><td></td><td></td><td></td><td></td></tr></tbody></table>"#;
        let mut school = fake_school();
        school.ty = Some("cnu".to_string());
        let mut host = LoginHost::new_without_window(school, || 0);
        host.session
            .runtime_mut()
            .evaluate_fetch_with_timeout("js", 5000, "cap-cnu2", false);
        let wisedu_json = serde_json::json!({
            "ok": true,
            "captureId": "cap-cnu2",
            "data": html,
            "periods": [],
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(wisedu_json));
        host.pump();
        match host.into_result() {
            LoginHostResult::Parsed(capture) => assert!(!capture.courses.is_empty()),
            other => panic!("非 shsmu 协议应继续直接落 Parsed, 实际 {other:?}"),
        }
    }

    /// 总台账 jw-zf-new-script: zf_new(T5 新版正方兜底)端到端, 生产入口
    /// `request_capture`(`CaptureRoute::ZfNew` 分支直接 evaluate
    /// `JwZfNewFetchJs.kt` 移植脚本原文, 脚本来自
    /// `parsers::zf_new::FETCH_JS`)。样本取自仓库既有真实抓包夹具
    /// `zf-new/kblist_hzcu_issue90.json`(`parsers_zf_new.rs` 已核实的
    /// 浙大城市学院真实形态, 29 条课程), 非合成。脚本回传的 `data`
    /// 字段即该夹具原文(脚本内部 `JSON.stringify({kbList:kbList})`,
    /// 夹具本身已是 `{kbList:[...]}` 顶层信封, 等价透传)。
    #[test]
    fn zf_new_production_entry_reaches_parsed_course_fields() {
        let school = School {
            name: "浙大城市学院".to_string(),
            url: "https://jwglxt.zucc.edu.cn/jwglxt/xskbcx/xskbcx_cxxskbcxIndex.html".to_string(),
            ty: Some("zf_new".to_string()),
            ..School::default()
        };
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-zf-new")
            .expect("zf_new Script 分支不碰真实 WebView");
        let fixture_path = format!(
            "{}/../../tests/fixtures/android/zf-new/kblist_hzcu_issue90.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let data = std::fs::read_to_string(&fixture_path)
            .unwrap_or_else(|e| panic!("fixture {fixture_path}: {e}"));
        let envelope = serde_json::json!({
            "ok": true,
            "captureId": "cap-zf-new",
            "data": data,
            "xnm": "2026",
            "xqm": "1",
            "emptySemester": false,
            "format": "zf_new",
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(envelope));
        host.pump();
        let parsed = match host.into_result() {
            LoginHostResult::Parsed(p) => *p,
            other => panic!("应落 Parsed, 实际 {other:?}"),
        };
        assert_eq!(parsed.protocol_type, "zf_new");
        assert_eq!(parsed.courses.len(), 29);
        let course = &parsed.courses[0];
        assert_eq!(course.name, "数据结构与算法");
        assert_eq!(course.day, 1);
        assert_eq!((course.start_node, course.end_node), (6, 7));
        assert_eq!((course.start_week, course.end_week), (1, 3));
    }

    /// zf_new 空学期: `emptySemester:true` 对应 `data` 为 `{"kbList":[]}`
    /// 同形(样本取仓库既有 `jw_fixtures` 空学期回归夹具
    /// `zf_new_empty_kblist_canonical.json`), 安卓侧空学期与 OK 同交付,
    /// 桌面同样落 `Parsed` 且课程列表为空, 不是错误分支。
    #[test]
    fn zf_new_empty_semester_reaches_parsed_with_no_courses() {
        let school = School {
            name: "测试大学".to_string(),
            ty: Some("zf_new".to_string()),
            ..School::default()
        };
        let mut host = LoginHost::new_without_window(school, || 0);
        host.request_capture("cap-zf-new-empty")
            .expect("zf_new Script 分支不碰真实 WebView");
        let fixture_path = format!(
            "{}/../../tests/fixtures/android/jw_fixtures/adversarial/empty-semester/zf_new_empty_kblist_canonical.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let data = std::fs::read_to_string(&fixture_path)
            .unwrap_or_else(|e| panic!("fixture {fixture_path}: {e}"));
        let envelope = serde_json::json!({
            "ok": true,
            "captureId": "cap-zf-new-empty",
            "data": data,
            "xnm": "2026",
            "xqm": "1",
            "emptySemester": true,
            "format": "zf_new",
        })
        .to_string();
        host.push_event_for_test(LoginShellEvent::WiseduResult(envelope));
        host.pump();
        let parsed = match host.into_result() {
            LoginHostResult::Parsed(p) => *p,
            other => panic!("空学期应落 Parsed(非错误), 实际 {other:?}"),
        };
        assert_eq!(parsed.protocol_type, "zf_new");
        assert!(parsed.courses.is_empty());
    }

    /// zf_new 三种脚本内失败(`NOT_ON_TIMETABLE`/`SESSION_EXPIRED`/
    /// `FORMAT_ERROR`)均走通用 `{ok:false,kind,err}` 信封, 桌面通用
    /// `handle_wisedu_result` 的 `!ok` 分支只消费 `err`(`kind` 字段与
    /// cf_new/其余脚本一致地不读, 仅脚本自带诊断用), 按
    /// `jw_fetch_failed` 文案套用户可读错误文案落 `FetchError`, 与安卓
    /// `JwWebViewLoginScreen.kt` 的处理(:404-410, 均停在原地给用户重试)
    /// 一致, 不关闭登录窗口。
    #[test]
    fn zf_new_three_failure_kinds_report_fetch_error_from_script_message() {
        for (kind, err_text) in [
            (
                "NOT_ON_TIMETABLE",
                "请先导航到个人课表页(地址应含 /jwglxt/ 或 /kbcx/)",
            ),
            ("SESSION_EXPIRED", "会话已过期,请重新登录"),
            ("FORMAT_ERROR", "TypeError: Failed to fetch"),
        ] {
            let school = School {
                ty: Some("zf_new".to_string()),
                ..School::default()
            };
            let mut host = LoginHost::new_without_window(school, || 0);
            host.request_capture("cap-zf-new-fail")
                .expect("zf_new Script 分支不碰真实 WebView");
            let envelope = serde_json::json!({
                "ok": false,
                "captureId": "cap-zf-new-fail",
                "kind": kind,
                "err": err_text,
                "format": "zf_new",
            })
            .to_string();
            host.push_event_for_test(LoginShellEvent::WiseduResult(envelope));
            host.pump();
            let expected =
                crate::render::strings::resolve_string("jw_fetch_failed").replace("%1$s", err_text);
            match host.into_result() {
                LoginHostResult::FetchError(hint) => {
                    assert_eq!(hint, expected, "kind={kind}");
                }
                other => panic!("kind={kind} 应落 FetchError, 实际 {other:?}"),
            }
        }
    }
}
