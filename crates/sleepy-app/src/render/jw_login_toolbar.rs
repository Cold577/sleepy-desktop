//! jw-login-toolbar 批: 教务登录页顶部工具条——对位安卓
//! `JwImportGlassChrome.kt:390-564`(`JwImportGlassToolbar` 经典分支,
//! `glasmioChromeEnabled()==false`)与
//! `JwWebViewLoginScreen.kt:472-594`(非玻璃 `TopAppBar`)两套实现共五个
//! 动作: 返回、编辑/提交网址、切换教务入口(`showAdapter` 时才显示)、
//! 切换电脑版/手机版网页、刷新。
//!
//! 桌面偏差记档(回复里同样写明, 不藏在注释里):
//! - `jw_glass_paint::paint_jw_glass_toolbar{,_progress}` 目前只画
//!   折叠/展开两个静态端点的**几何占位**(模块头原话:"动作簇…先整体画成
//!   一个占位容器矩形", "具体各控件的内部几何留给后续批次"), 没有真正
//!   可点的图标按钮, 也没有弹簧展开动画与拖拽停靠。本模块需要五个
//!   **真正可点**的按钮, 因此没有调用那个占位函数, 改为与
//!   `jw_import_capture_bar.rs` 同一惯例——单一绘制函数按 `glass` 参数
//!   切换填色/圆角, 经典与玻璃共用同一套按钮几何与点击判定, 只有底板
//!   视觉不同。液态玻璃的弹簧展开/拖拽停靠动画留给后续批次接入
//!   `jw_glass_paint`/`jw_glass_toolbar_motion`/`jw_glass_interaction`
//!   时再替换本模块的绘制实现, 不改变本模块对外的 `JwLoginToolbarAction`
//!   契约。
//! - 工具条画在 egui 主窗口里, 登录网页是独立 wry 子窗口、原生层级更高,
//!   会整块盖住 egui 画的任何内容(同一限制见 `host_wiring.rs`
//!   `sync_webview_visibility` 文档)。main.rs 已把网页区域(`web_rect`)
//!   收在工具条矩形**之下**, 工具条因此不会被网页盖住; 但反过来说,
//!   工具条也不能探出这块预留区域去盖网页(拖进网页区域的那部分会被
//!   网页原生层盖住、点不到)。本批不接拖拽(安卓
//!   `jwDraggableGlassControl` 对位缺口), 工具条固定贴顶, 没有"拖出
//!   预留区域"的风险, 因此不需要为此另加裁剪或限位逻辑。

use egui::{CornerRadius, Rect, Sense, Vec2};

use crate::render::icons::{
    paint_icon, ARROW_BACK_OUTLINED, ARROW_BACK_ROUNDED, CHECK_OUTLINED, CHECK_ROUNDED,
    COMPUTER_OUTLINED, COMPUTER_ROUNDED, EDIT_OUTLINED, EDIT_ROUNDED, PHONE_ANDROID_OUTLINED,
    PHONE_ANDROID_ROUNDED, REFRESH_OUTLINED, REFRESH_ROUNDED, SCHOOL_OUTLINED, SCHOOL_ROUNDED,
};
use crate::render::strings::resolve_string_locale;
use crate::screens::mine::settings::layout::LIQUID_GLASS_CARD_CORNER_DP;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::type_scale::{text_format, TypeToken};

/// 本帧绘制产出的点击动作。`Back`/`Refresh`/`ToggleUa`/`ChooseAdapter`
/// 四个即点即触发; 编辑网址分两步(先 `StartEditingUrl` 进入编辑态,
/// 再 `SubmitUrl` 提交), 对位安卓同一个按钮按 `editingUrl` 切文案/图标
/// 与行为(:522-531、JwImportGlassChrome.kt :474/:484)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JwLoginToolbarAction {
    None,
    /// 对位 :511/`onBack`: 调用方据当前是否在编辑网址决定"退出编辑"还是
    /// "取消抓取并关闭登录页", 本模块不持有编辑态, 只产出点击信号。
    Back,
    /// 对位 :529 `editingUrl = true` 分支: 调用方应将 `url_draft` 重置为
    /// 当前网页地址(`currentUrl`)后把编辑态置真。
    StartEditingUrl,
    /// 对位 :524/`onSubmit`: 调用方取 `url_draft` 过
    /// `config::normalize_submitted_url` 校验后决定是否导航。
    SubmitUrl,
    /// 对位 :545/`onChooseAdapter`。
    ChooseAdapter,
    /// 对位 :561-562/`onToggleUa`。
    ToggleUa,
    /// 对位 :578/`onRefresh`。
    Refresh,
}

/// 绘制所需的跨帧编辑态, 全部由调用方(`main.rs`/`ShellApp`)持有——本
/// 模块是纯绘制 + 点击判定, 不持有任何状态字段(与 `jw_import_capture_bar`
/// 同一惯例)。
pub struct JwLoginToolbarState<'a> {
    /// 当前网页地址(对位安卓 `currentUrl`, 由导航回调回写), 非编辑态时
    /// 显示用。
    pub current_url: &'a str,
    /// 地址编辑框当前内容(进入编辑态时调用方应先写入 `current_url`);
    /// 提交按钮点击时(`SubmitUrl`)本模块不读取也不清空它, 校验与导航由
    /// 调用方用这份草稿自行完成。
    pub url_draft: &'a mut String,
    /// 是否处于编辑网址态(对位安卓 `editingUrl`)。
    pub editing_url: bool,
    /// 是否显示"切换教务入口"按钮(对位安卓 `sgAdapters.size > 1`,
    /// JwWebViewLoginScreen.kt:542/JwImportGlassChrome.kt `showAdapter`
    /// 入参, 调用方按同一判据算好后传入)。
    pub show_adapter: bool,
    /// 当前是否桌面 UA(对位安卓 `desktopUa`), 决定图标与下一次点击后的
    /// 文案方向(桌面态显示"切回手机版"图标, 反之同理)。
    pub desktop_ua: bool,
}

const BUTTON_SIZE_DP: f32 = 40.0;
const ICON_SIZE_DP: f32 = 22.0;
const H_PADDING_DP: f32 = 12.0;
const ITEM_GAP_DP: f32 = 4.0;
/// 次要动作(刷新/切换UA/切换入口)收起后, 地址区至少保留的宽度——
/// 低于这个宽度就整体收起次要动作(功能错误#2 建议"窄窗收起次要
/// 动作"), 保证地址区不会被挤没、也不会让按钮热区互相重叠。
const MIN_ADDRESS_WIDTH_DP: f32 = 48.0;

/// 绘制登录页顶部工具条, 返回本帧点击动作(调用方据此驱动
/// `LoginHost`/编辑态/`sgAdapterDialog` 等既有状态机, 本函数本身不触发
/// 任何副作用)。`rect` 为分配给工具条的整块区域(main.rs 已把高度钳到
/// `ui.available_rect_before_wrap()` 的实际可用高度, 见该处调用点),
/// `rect` 与本函数内部的全部几何常量统一用点(dp)布局——egui 已经自己
/// 按 `pixels_per_point` 把点换算成物理像素, 这里不应再乘一次像素比,
/// 否则高分屏下按钮/间距被放大两次, 窄窗 + 高缩放时地址区会被挤到
/// 零宽、相邻热区还会重叠(功能错误#2); `glass` 决定底板填色,
/// 经典/玻璃按钮两处图标来源不同(`Icons.Outlined.*`/`Icons.Rounded.*`,
/// 对位安卓同一套经典/玻璃图标分支选择), 其余尺寸与点击几何一致——与
/// `jw_import_capture_bar.rs` 同一惯例, 不为两套主题另造两套几何规范。
/// 编辑网址态下(体验问题#13)以及窗口窄到放不下全部动作时, 刷新/
/// 切换UA/切换入口三个次要动作整体收起, 把宽度还给地址/输入框, 与
/// 安卓经典工具条 :541-581 仅在非编辑态展示这些动作一致。
pub fn paint_jw_login_toolbar(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    locale: &str,
    rect: Rect,
    glass: bool,
    state: &mut JwLoginToolbarState<'_>,
) -> JwLoginToolbarAction {
    let mut action = JwLoginToolbarAction::None;

    let fill = if glass {
        scheme.surface_container_high.gamma_multiply(0.92)
    } else {
        scheme.surface
    };
    let corner = if glass {
        LIQUID_GLASS_CARD_CORNER_DP
    } else {
        0.0
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(corner as u8), fill);

    let button_size = BUTTON_SIZE_DP;
    let icon_size = ICON_SIZE_DP;
    let h_pad = H_PADDING_DP;
    let item_gap = ITEM_GAP_DP;
    let button_y = rect.center().y - button_size / 2.0;

    // 次要动作是否展示: 编辑网址态下一律隐藏(体验问题#13); 非编辑态下
    // 按当前可用宽度算——左侧返回簇 + 右侧"编辑/提交"簇是硬性必留区,
    // 再加上展示全部次要动作所需宽度后, 留给地址区的宽度仍 >=
    // `MIN_ADDRESS_WIDTH_DP` 才展示, 否则整体收起(功能错误#2)。
    let secondary_button_count = 2 + if state.show_adapter { 1 } else { 0 };
    let back_cluster_width = h_pad + button_size + item_gap;
    let edit_only_right_width = h_pad + button_size;
    let secondary_right_width =
        edit_only_right_width + secondary_button_count as f32 * (button_size + item_gap);
    let show_secondary = !state.editing_url
        && rect.width() - back_cluster_width - secondary_right_width >= MIN_ADDRESS_WIDTH_DP;

    let icon_button = |ui: &mut egui::Ui,
                       x: f32,
                       icon: &crate::render::icons::Icon,
                       label: String|
     -> egui::Response {
        let btn_rect = Rect::from_min_size(egui::pos2(x, button_y), Vec2::splat(button_size));
        let response = ui
            .interact(
                btn_rect,
                ui.scope_id().with(("jw_login_toolbar", label.as_str())),
                Sense::click(),
            )
            .on_hover_text(label);
        let tint = if response.hovered() {
            scheme.primary
        } else {
            scheme.on_surface
        };
        paint_icon(
            ui.painter(),
            icon,
            Rect::from_center_size(btn_rect.center(), Vec2::splat(icon_size)),
            tint,
        );
        response
    };

    // 左侧: 返回按钮, 始终贴左(对位 :507-516/:438-446 两处都锚定左上)。
    let back_icon = if glass {
        &ARROW_BACK_ROUNDED
    } else {
        &ARROW_BACK_OUTLINED
    };
    let back_label = resolve_string_locale("back", locale);
    if icon_button(ui, rect.min.x + h_pad, back_icon, back_label).clicked() {
        action = JwLoginToolbarAction::Back;
    }

    // 右侧动作簇从右往左排布, 对位安卓展开态簇内自右向左: 刷新、切换UA、
    // (可选)切换入口、编辑/提交。先把簇外各按钮依次算好右边界, 剩余宽度
    // 留给地址/地址栏。
    let mut cursor_right = rect.max.x - h_pad;

    if show_secondary {
        let refresh_icon = if glass {
            &REFRESH_ROUNDED
        } else {
            &REFRESH_OUTLINED
        };
        let refresh_label = resolve_string_locale("jw_refresh", locale);
        cursor_right -= button_size;
        if icon_button(ui, cursor_right, refresh_icon, refresh_label).clicked() {
            action = JwLoginToolbarAction::Refresh;
        }
        cursor_right -= item_gap;

        let (toggle_icon, toggle_label_key) = if state.desktop_ua {
            (
                if glass {
                    &PHONE_ANDROID_ROUNDED
                } else {
                    &PHONE_ANDROID_OUTLINED
                },
                "jw_toggle_mobile_ua",
            )
        } else {
            (
                if glass {
                    &COMPUTER_ROUNDED
                } else {
                    &COMPUTER_OUTLINED
                },
                "jw_toggle_desktop_ua",
            )
        };
        let toggle_label = resolve_string_locale(toggle_label_key, locale);
        cursor_right -= button_size;
        if icon_button(ui, cursor_right, toggle_icon, toggle_label).clicked() {
            action = JwLoginToolbarAction::ToggleUa;
        }
        cursor_right -= item_gap;

        if state.show_adapter {
            let adapter_icon = if glass {
                &SCHOOL_ROUNDED
            } else {
                &SCHOOL_OUTLINED
            };
            let adapter_label = resolve_string_locale("jw_select_academic_adapter", locale);
            cursor_right -= button_size;
            if icon_button(ui, cursor_right, adapter_icon, adapter_label).clicked() {
                action = JwLoginToolbarAction::ChooseAdapter;
            }
            cursor_right -= item_gap;
        }
    }

    let edit_icon = if state.editing_url {
        if glass {
            &CHECK_ROUNDED
        } else {
            &CHECK_OUTLINED
        }
    } else if glass {
        &EDIT_ROUNDED
    } else {
        &EDIT_OUTLINED
    };
    let edit_label_key = if state.editing_url {
        "jw_url_submit"
    } else {
        "jw_edit_url"
    };
    let edit_label = resolve_string_locale(edit_label_key, locale);
    cursor_right -= button_size;
    let edit_button_x = cursor_right;
    if icon_button(ui, edit_button_x, edit_icon, edit_label).clicked() {
        action = if state.editing_url {
            JwLoginToolbarAction::SubmitUrl
        } else {
            JwLoginToolbarAction::StartEditingUrl
        };
    }

    // 中段: 编辑态下是地址输入框(对位 :478-488 `TextField`), 非编辑态下
    // 是当前地址只读文本(对位 :497-503), 都占据返回按钮与右侧动作簇
    // 之间剩余的全部宽度。
    let mid_min_x = rect.min.x + h_pad + button_size + item_gap;
    let mid_max_x = (edit_button_x - item_gap).max(mid_min_x);
    let mid_rect = Rect::from_min_max(
        egui::pos2(mid_min_x, rect.min.y),
        egui::pos2(mid_max_x, rect.max.y),
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(mid_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            ui.set_width(mid_rect.width().max(0.0));
            if state.editing_url {
                let output = egui::TextEdit::singleline(state.url_draft)
                    .hint_text(resolve_string_locale("jw_url_hint", locale))
                    .desired_width(mid_rect.width().max(0.0))
                    .show(ui);
                if output.response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    action = JwLoginToolbarAction::SubmitUrl;
                }
            } else {
                let mut format = text_format(TypeToken::BodyMedium);
                format.color = scheme.on_surface_variant;
                ui.label(egui::text::LayoutJob::single_section(
                    state.current_url.to_string(),
                    format,
                ));
            }
        },
    );

    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, Modifiers, PointerButton, RawInput, Rect as EguiRect};

    fn scheme() -> WakeUpColorScheme {
        crate::theme::palette::light_scheme()
    }

    fn app_ctx() -> Context {
        let ctx = Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        ctx
    }

    fn base_input() -> RawInput {
        RawInput {
            screen_rect: Some(EguiRect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 64.0),
            )),
            ..Default::default()
        }
    }

    fn click_at(pos: egui::Pos2) -> RawInput {
        RawInput {
            events: vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::default(),
                },
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::default(),
                },
            ],
            ..base_input()
        }
    }

    fn toolbar_rect() -> EguiRect {
        EguiRect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(600.0, 64.0))
    }

    fn run_once(
        ctx: &Context,
        input: RawInput,
        state: &mut JwLoginToolbarState<'_>,
        glass: bool,
    ) -> JwLoginToolbarAction {
        run_once_rect(ctx, toolbar_rect(), input, state, glass)
    }

    /// 同 `run_once`, 额外接受自定义工具条矩形, 供窄窗口收起次要动作的
    /// 测试复用——两帧空画与真正点击帧都要用同一个矩形, 否则命中位置
    /// 缓存对不上。
    fn run_once_rect(
        ctx: &Context,
        rect: EguiRect,
        input: RawInput,
        state: &mut JwLoginToolbarState<'_>,
        glass: bool,
    ) -> JwLoginToolbarAction {
        let scheme = scheme();
        // egui 用上一帧记录的控件位置做命中测试, 首帧画出控件后才知道
        // 它们的位置, 同一帧内发的指针事件因此点不中任何控件。先用同一
        // 个 Context 空画两帧(不带指针事件)建立好位置缓存, 再把真正
        // 带点击事件的输入喂给下一帧, 命中测试才会用到刚画出的正确
        // 位置。
        for _ in 0..2 {
            let mut warm_up = ctx.run_ui(base_input(), |ui| {
                let _ = paint_jw_login_toolbar(ui, &scheme, "zh-CN", rect, glass, state);
            });
            warm_up.textures_delta.clear();
        }
        let mut action = JwLoginToolbarAction::None;
        let mut out = ctx.run_ui(input, |ui| {
            action = paint_jw_login_toolbar(ui, &scheme, "zh-CN", rect, glass, state);
        });
        out.textures_delta.clear();
        action
    }

    // 几何推导(点布局, 600 宽, 与 `paint_jw_login_toolbar` 内部布局
    // 常量同口径, 不随实现改动静默漂移——改了布局常量这里的断言会跟着
    // 失败, 而不是继续用错位坐标误判"点不中"): h_pad=12, button=40,
    // item_gap=4。返回按钮贴左, center=(12+20, 32)=(32,32)。右侧动作簇
    // 从右往左: 刷新 center=(568,32), 切换UA center=(524,32), (无适配器时)
    // 编辑/提交 center=(480,32)。
    const BACK_CENTER: egui::Pos2 = egui::pos2(32.0, 32.0);
    const REFRESH_CENTER: egui::Pos2 = egui::pos2(568.0, 32.0);
    const TOGGLE_UA_CENTER: egui::Pos2 = egui::pos2(524.0, 32.0);
    const EDIT_CENTER_NO_ADAPTER: egui::Pos2 = egui::pos2(480.0, 32.0);
    // 有适配器按钮时, 编辑/提交与切换UA之间多插一个(宽度 40+间距 4),
    // 编辑按钮因此左移 44。
    const ADAPTER_CENTER: egui::Pos2 = egui::pos2(480.0, 32.0);
    const EDIT_CENTER_WITH_ADAPTER: egui::Pos2 = egui::pos2(436.0, 32.0);

    fn idle_state(draft: &mut String) -> JwLoginToolbarState<'_> {
        JwLoginToolbarState {
            current_url: "https://jw.example.edu.cn/portal",
            url_draft: draft,
            editing_url: false,
            show_adapter: false,
            desktop_ua: false,
        }
    }

    #[test]
    fn idle_frame_produces_no_action() {
        let ctx = app_ctx();
        let mut draft = String::new();
        let mut state = idle_state(&mut draft);
        let action = run_once(&ctx, base_input(), &mut state, false);
        assert_eq!(action, JwLoginToolbarAction::None);
    }

    #[test]
    fn back_button_click_returns_back() {
        let ctx = app_ctx();
        let mut draft = String::new();
        let mut state = idle_state(&mut draft);
        let action = run_once(&ctx, click_at(BACK_CENTER), &mut state, false);
        assert_eq!(action, JwLoginToolbarAction::Back);
    }

    #[test]
    fn refresh_button_click_returns_refresh() {
        let ctx = app_ctx();
        let mut draft = String::new();
        let mut state = idle_state(&mut draft);
        let action = run_once(&ctx, click_at(REFRESH_CENTER), &mut state, false);
        assert_eq!(action, JwLoginToolbarAction::Refresh);
    }

    #[test]
    fn toggle_ua_button_click_returns_toggle_ua() {
        let ctx = app_ctx();
        let mut draft = String::new();
        let mut state = idle_state(&mut draft);
        let action = run_once(&ctx, click_at(TOGGLE_UA_CENTER), &mut state, false);
        assert_eq!(action, JwLoginToolbarAction::ToggleUa);
    }

    #[test]
    fn edit_button_click_without_adapter_returns_start_editing() {
        let ctx = app_ctx();
        let mut draft = String::new();
        let mut state = idle_state(&mut draft);
        let action = run_once(&ctx, click_at(EDIT_CENTER_NO_ADAPTER), &mut state, false);
        assert_eq!(action, JwLoginToolbarAction::StartEditingUrl);
    }

    /// 对位安卓 :522-524: 编辑态下同一按钮点击产出提交信号, 不是再次
    /// 进入编辑态。
    #[test]
    fn edit_button_click_while_editing_returns_submit() {
        let ctx = app_ctx();
        let mut draft = "https://new.example.edu.cn".to_string();
        let mut state = JwLoginToolbarState {
            current_url: "https://jw.example.edu.cn/portal",
            url_draft: &mut draft,
            editing_url: true,
            show_adapter: false,
            desktop_ua: false,
        };
        let action = run_once(&ctx, click_at(EDIT_CENTER_NO_ADAPTER), &mut state, false);
        assert_eq!(action, JwLoginToolbarAction::SubmitUrl);
    }

    /// 对位安卓 JwWebViewLoginScreen.kt:542 `sgAdapters.size > 1` 才显示:
    /// `show_adapter=true` 时多出一个按钮, 其右侧的编辑按钮因此左移。
    #[test]
    fn adapter_button_shown_and_clickable_when_show_adapter_true() {
        let ctx = app_ctx();
        let mut draft = String::new();
        let mut state = JwLoginToolbarState {
            current_url: "https://jw.example.edu.cn/portal",
            url_draft: &mut draft,
            editing_url: false,
            show_adapter: true,
            desktop_ua: false,
        };
        let action = run_once(&ctx, click_at(ADAPTER_CENTER), &mut state, true);
        assert_eq!(action, JwLoginToolbarAction::ChooseAdapter);

        let mut draft2 = String::new();
        let mut state2 = JwLoginToolbarState {
            current_url: "https://jw.example.edu.cn/portal",
            url_draft: &mut draft2,
            editing_url: false,
            show_adapter: true,
            desktop_ua: false,
        };
        let action2 = run_once(&ctx, click_at(EDIT_CENTER_WITH_ADAPTER), &mut state2, true);
        assert_eq!(action2, JwLoginToolbarAction::StartEditingUrl);
    }

    /// 返回键在编辑网址态时只退出编辑(本模块只产出点击信号本身, 具体
    /// "退出编辑"由调用方`main.rs`按收到的 `Back` + 自己持有的
    /// `editing_url` 状态执行; 这里只验证编辑态下点返回键仍然是同一个
    /// `Back` 信号, 由调用方分流, 对位安卓 :454-458 `BackHandler`)。
    #[test]
    fn back_click_while_editing_still_returns_back_signal() {
        let ctx = app_ctx();
        let mut draft = "https://half-typed".to_string();
        let mut state = JwLoginToolbarState {
            current_url: "https://jw.example.edu.cn/portal",
            url_draft: &mut draft,
            editing_url: true,
            show_adapter: false,
            desktop_ua: false,
        };
        let action = run_once(&ctx, click_at(BACK_CENTER), &mut state, false);
        assert_eq!(action, JwLoginToolbarAction::Back);
    }

    /// 功能错误#2: 高分屏/窄窗重复缩放导致地址区归零、按钮热区重叠,
    /// 建议统一点布局并在窄窗收起次要动作——这里直接用窄矩形验证收起
    /// 确实发生, 且剩下的返回/编辑两个热区互不重叠。
    fn narrow_toolbar_rect() -> EguiRect {
        EguiRect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(150.0, 64.0))
    }

    #[test]
    fn narrow_toolbar_collapses_secondary_actions_without_overlap() {
        let ctx = app_ctx();
        let mut draft = String::new();
        let mut state = idle_state(&mut draft);
        let rect = narrow_toolbar_rect();

        // 次要动作(刷新/切换UA)整体收起后, 它们原本可能出现的中段区域
        // 点不中任何控件。
        let mid_click = run_once_rect(
            &ctx,
            rect,
            click_at(egui::pos2(74.0, 32.0)),
            &mut state,
            false,
        );
        assert_eq!(mid_click, JwLoginToolbarAction::None);

        // 返回按钮(贴左, center=(12+20,32)=(32,32))与编辑按钮(贴右,
        // center=(150-12-40+20,32)=(118,32))之间留出了正宽度的地址区,
        // 而不是互相覆盖——两处点击命中各自对应的动作, 不是同一个。
        let back_action = run_once_rect(
            &ctx,
            rect,
            click_at(egui::pos2(32.0, 32.0)),
            &mut state,
            false,
        );
        assert_eq!(back_action, JwLoginToolbarAction::Back);
        let edit_action = run_once_rect(
            &ctx,
            rect,
            click_at(egui::pos2(118.0, 32.0)),
            &mut state,
            false,
        );
        assert_eq!(edit_action, JwLoginToolbarAction::StartEditingUrl);
    }

    #[test]
    fn narrow_toolbar_leaves_positive_width_address_area() {
        // 用与生产代码一致的公式复算收起次要动作后的地址区宽度, 断言
        // 它大于零而不是被挤没——`MIN_ADDRESS_WIDTH_DP` 存在的意义就是
        // 保证这一点, 这里直接校验常量选取确实达到了目的。
        let rect = narrow_toolbar_rect();
        let back_cluster_width = H_PADDING_DP + BUTTON_SIZE_DP + ITEM_GAP_DP;
        let edit_only_right_width = H_PADDING_DP + BUTTON_SIZE_DP;
        let mid_min_x = back_cluster_width;
        let mid_max_x = rect.width() - edit_only_right_width - ITEM_GAP_DP;
        assert!(
            mid_max_x - mid_min_x > 0.0,
            "窄窗口收起次要动作后地址区宽度应大于 0"
        );
    }

    /// 体验问题#13: 编辑网址时隐藏刷新/切换UA/切换入口, 宽度还给输入框。
    #[test]
    fn editing_url_hides_secondary_actions_and_returns_width_to_address() {
        let ctx = app_ctx();
        let mut draft = "https://half-typed".to_string();
        let mut state = JwLoginToolbarState {
            current_url: "https://jw.example.edu.cn/portal",
            url_draft: &mut draft,
            editing_url: true,
            show_adapter: false,
            desktop_ua: false,
        };
        // 原切换UA按钮的位置编辑态下已经不是任何控件——次要动作整体
        // 隐藏, 不止是暂时不可点。
        let none_action = run_once(&ctx, click_at(TOGGLE_UA_CENTER), &mut state, false);
        assert_eq!(none_action, JwLoginToolbarAction::None);
        // 提交按钮贴右边界(原刷新按钮的坐标, 现在是提交按钮的坐标)——
        // 宽度已经还给地址输入框, 与安卓经典工具条仅在非编辑态展示这些
        // 动作一致(登录页 :541-581)。
        let action = run_once(&ctx, click_at(REFRESH_CENTER), &mut state, false);
        assert_eq!(action, JwLoginToolbarAction::SubmitUrl);
    }
}
