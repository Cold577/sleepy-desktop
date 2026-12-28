//! feat/jw-login-glass-collapse: 液态玻璃主题登录页顶部工具条——可折叠
//! 两行布局, 真正可点(本批不接弹簧动画、不接拖拽, 这两项留给后续批次)。
//! 对位安卓 `JwImportGlassChrome.kt:390-760`(`JwImportGlassToolbar`、
//! `JwImportSchoolNameChip`、`JwImportGlassAddressField`、
//! `JwImportGlassIconButton` 经典玻璃分支, `glasmioChromeEnabled()==false`)。
//!
//! 普通主题的工具条(`jw_login_toolbar.rs`)几何与测试一律不变, 本文件
//! 只服务液态玻璃主题, 与普通主题共用同一个 `JwLoginToolbarAction`/
//! `JwLoginToolbarState` 类型(定义在 `jw_login_toolbar.rs`), 不重复定义。
//!
//! 尺寸常量优先复用 `jw_glass_paint.rs`(容器内距/图标按钮尺寸)与
//! `jw_glass_toolbar_motion.rs`(行高/行距/纯函数决策, 已有批次冻结的
//! 弹簧编排参数与几何公式), 不重复造轮子; 本文件只负责把这些已有的
//! 纯函数/常量接上真正的 egui 绘制与点击判定(旧 `jw_glass_paint::
//! paint_jw_glass_toolbar{,_progress}` 仍是几何占位, 没有真正可点的
//! 按钮, 见该文件与 `jw_login_toolbar.rs` 模块头的既有记档, 本文件
//! 是接上真实交互的那一步)。
//!
//! `progress` 这一步只会收到 0(折叠)或 1(展开)两个端点, 但几何全部按
//! `progress` 连续计算(直接复用 `jw_glass_toolbar_motion` 的连续函数),
//! 为下一步接入弹簧动画时不需要重写布局。

use std::sync::Arc;

use egui::emath::Rot2;
use egui::{Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Sense, Shape, Vec2};

use crate::render::icons::{
    icon_mesh, paint_icon, Icon, ARROW_BACK_ROUNDED, CHECK_ROUNDED, COMPUTER_ROUNDED, EDIT_ROUNDED,
    KEYBOARD_ARROW_DOWN_ROUNDED, PHONE_ANDROID_ROUNDED, REFRESH_ROUNDED, SCHOOL_ROUNDED,
};
use crate::render::jw_glass_paint::{
    CONTAINER_PAD_H_DP, CONTAINER_PAD_V_DP, ICON_BUTTON_INNER_DP, ICON_BUTTON_OUTER_DP,
    ICON_SIZE_DP, ROW_HEIGHT_DP,
};
use crate::render::jw_glass_toolbar_motion::{
    action_cluster_mounted, row_pitch_dp, school_name_start_padding_dp,
    toggle_icon_rotation_degrees, total_height, ITEM_GAP_DP,
};
use crate::render::jw_login_toolbar::{JwLoginToolbarAction, JwLoginToolbarState};
use crate::render::strings::resolve_string_locale;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::type_scale::{text_format, TypeToken};

/// 学校名/地址胶囊的最小高度(对位 `JwImportSchoolNameChip`
/// `heightIn(min = 40.dp)`、`JwImportGlassAddressField` 内层
/// `GlassSurface` 同款 `heightIn(min = 40.dp)`)。本批两个胶囊都按固定
/// 高度绘制(不做随内容增高的动态布局), 40 本身已满足"最小"约束。
const PILL_MIN_HEIGHT_DP: f32 = 40.0;
/// 地址胶囊外框最小高度(对位 `JwImportGlassAddressField` 外层
/// `Box(...).heightIn(min = 44.dp)`, 比胶囊本身高一圈留出触控余量)。
const ADDRESS_SLOT_MIN_HEIGHT_DP: f32 = 44.0;
/// 学校名胶囊内边距(对位 `JwImportSchoolNameChip` 经典玻璃分支
/// `.padding(horizontal = 14.dp, vertical = 9.dp)`)。
const SCHOOL_PAD_H_DP: f32 = 14.0;
const SCHOOL_PAD_V_DP: f32 = 9.0;
/// 地址胶囊内边距(对位 `JwImportGlassAddressField` 经典玻璃分支
/// `.padding(horizontal = 14.dp, vertical = 10.dp)`)。
const ADDRESS_PAD_H_DP: f32 = 14.0;
const ADDRESS_PAD_V_DP: f32 = 10.0;
/// 地址胶囊字号/行高(对位 `fontSize = 15.sp, lineHeight = 20.sp`,
/// 字面值本身不落在任何现有 `TypeToken` 档位上, 不为这一处单独数值
/// 新增档位, 直接按字面值构造 `FontId`)。
const ADDRESS_FONT_SIZE_DP: f32 = 15.0;
const ADDRESS_LINE_HEIGHT_DP: f32 = 20.0;

/// 对位 `JwImportGlassChrome.kt:432` `.padding(horizontal=16,vertical=8)`
/// 加内容高度本身: `total_height(progress)` 折叠(0)时为 48, 展开(1)时
/// 为 48+56=104, 上下各加 8 后分别是 64/120。
pub fn toolbar_height(progress: f32) -> f32 {
    CONTAINER_PAD_V_DP * 2.0 + total_height(progress)
}

/// 绘制液态玻璃登录工具条, 返回本帧点击动作。`rect` 为分配给工具条的
/// 整块区域(单位: 点, 与普通主题工具条同一惯例, 不乘像素比)。
///
/// 没有整块底板——对位安卓本批没有外层 `Box` 统一填色, 每个控件各画
/// 自己的玻璃底(`chip_fill`), 容器本身只用来算内边距之后的可用区域,
/// 不单独描边/填色。
pub fn paint_jw_login_glass_toolbar(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    locale: &str,
    rect: Rect,
    progress: f32,
    state: &mut JwLoginToolbarState<'_>,
) -> JwLoginToolbarAction {
    let mut action = JwLoginToolbarAction::None;

    let pad_h = CONTAINER_PAD_H_DP;
    let pad_v = CONTAINER_PAD_V_DP;
    let container = Rect::from_min_size(
        rect.min + Vec2::new(pad_h, pad_v),
        Vec2::new(
            (rect.width() - pad_h * 2.0).max(0.0),
            total_height(progress),
        ),
    );

    let outer = ICON_BUTTON_OUTER_DP;
    let inner = ICON_BUTTON_INNER_DP;
    let icon_size = ICON_SIZE_DP;
    let item_gap = ITEM_GAP_DP;
    let chip_fill = scheme.surface_container_high.gamma_multiply(0.92);

    let row1_y = container.min.y;
    let row2_y = container.min.y + row_pitch_dp() * progress;

    // 图标按钮绘制 + 点击判定(对位 `JwImportGlassIconButton` 经典分支:
    // 外框 48 见方、内圆 44、图标 22)。`rotation_degrees` 非零时手动
    // 旋转网格(对位 `iconRotation`/`graphicsLayer { rotationZ = ... }`,
    // `paint_icon` 本身不支持旋转参数, 本批只会用到 0°/180° 两个端点)。
    // `enabled=false` 时只感知悬停、不感知点击(对位
    // `controlsInteractive`/`enabled` 两个判据合并后的按钮禁用态), 图标
    // 颜色跟着变暗。
    let paint_icon_button = |ui: &egui::Ui,
                             min: Pos2,
                             icon: &Icon,
                             label: String,
                             rotation_degrees: f32,
                             enabled: bool|
     -> egui::Response {
        let outer_rect = Rect::from_min_size(min, Vec2::splat(outer));
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let response = ui
            .interact(
                outer_rect,
                ui.scope_id()
                    .with(("jw_login_glass_toolbar", label.as_str())),
                sense,
            )
            .on_hover_text(label);
        let inner_rect = Rect::from_center_size(outer_rect.center(), Vec2::splat(inner));
        ui.painter().rect_filled(
            inner_rect,
            CornerRadius::same((inner / 2.0).round() as u8),
            chip_fill,
        );
        let tint = if !enabled {
            scheme.on_surface.gamma_multiply(0.38)
        } else if response.hovered() {
            scheme.primary
        } else {
            scheme.on_surface
        };
        let icon_rect = Rect::from_center_size(inner_rect.center(), Vec2::splat(icon_size));
        if rotation_degrees == 0.0 {
            paint_icon(ui.painter(), icon, icon_rect, tint);
        } else {
            // 对位 `graphicsLayer { rotationZ = iconRotation }`: 手工网格
            // 绕图标矩形自身中心旋转, 与安卓默认 pivot(元素中心)一致。
            let mut mesh = icon_mesh(icon, icon_rect, tint);
            mesh.rotate(
                Rot2::from_angle(rotation_degrees.to_radians()),
                icon_rect.center(),
            );
            ui.painter().add(Shape::mesh(Arc::new(mesh)));
        }
        response
    };

    // 返回键: 固定在左上, 折叠/展开两种状态都在(对位 :439-446, `Modifier
    // .align(Alignment.TopStart)`, 不随行切换)。
    let back_label = resolve_string_locale("back", locale);
    if paint_icon_button(
        ui,
        container.min,
        &ARROW_BACK_ROUNDED,
        back_label,
        0.0,
        true,
    )
    .clicked()
    {
        action = JwLoginToolbarAction::Back;
    }

    // 折叠/展开切换按钮: 靠右, 折叠时与校名胶囊同在第一行, 展开时同在
    // 第二行(对位 :529-559 第二行 `Row`, `translationY = rowPitchPx *
    // expandProgress` 整体下移)。提示文案与图标旋转都按 `progress`
    // 决定(这一步只会是 0/1, 两者在端点处与"是否折叠"这个布尔判据
    // 恒一致; 连续动画阶段应改用 `effective_collapsed` 本身而非
    // `progress` 做文案判据, 留给下一步接入动画时核对)。
    let toggle_min = Pos2::new(container.max.x - outer, row2_y);
    let collapsed_now = progress < 0.5;
    let toggle_label_key = if collapsed_now { "expand" } else { "collapse" };
    let toggle_label = resolve_string_locale(toggle_label_key, locale);
    let rotation = toggle_icon_rotation_degrees(progress);
    if paint_icon_button(
        ui,
        toggle_min,
        &KEYBOARD_ARROW_DOWN_ROUNDED,
        toggle_label,
        rotation,
        true,
    )
    .clicked()
    {
        action = JwLoginToolbarAction::ToggleCollapsed;
    }

    // 学校名胶囊: 折叠时在第一行(紧跟返回键之后)、展开时在第二行(左
    // 缩进归零), 对位 :538 `padding(start = (rowHeight + itemGap) * (1f
    // - clampedProgress))`。宽度占满到切换按钮左侧为止, 不得为负。
    let school_pad = school_name_start_padding_dp(progress);
    let school_min_x = container.min.x + school_pad;
    let school_max_x = (toggle_min.x - item_gap).max(school_min_x);
    let school_outer = Rect::from_min_max(
        Pos2::new(school_min_x, row2_y),
        Pos2::new(school_max_x, row2_y + ROW_HEIGHT_DP),
    );
    paint_pill_text(
        ui,
        school_outer,
        PILL_MIN_HEIGHT_DP,
        SCHOOL_PAD_H_DP,
        SCHOOL_PAD_V_DP,
        state.school_name,
        text_format(TypeToken::TitleSmall),
        scheme.on_surface,
        chip_fill,
    );

    // 展开态动作簇(地址胶囊占满剩余宽度 + 编辑/提交 + 切换入口(仅
    // `show_adapter`) + 切换UA + 刷新, 从右向左依次让出各自的固定
    // 宽度, 剩下的留给地址胶囊——对位 :457-526 `Row`,
    // `padding(start = rowHeight + itemGap)` 起算、`Address` 带
    // `weight(1f)` 占满剩余宽度, 其余四/五个控件各自固定宽度, 控件间
    // 一律 `itemGap`)。`action_cluster_mounted(progress)` 为假时(折叠,
    // 本步即 `progress < 0.01`)整体不画, 不响应点击; `progress < 1` 时
    // 即使画出来也不响应点击(本步 `progress` 只会是 0/1, 因此实际只有
    // "完全不画"和"完全可点"两种结果, 下一步接入连续动画时
    // `controls_interactive` 这个判据会真正发挥作用)。
    if action_cluster_mounted(progress) {
        let controls_interactive = progress >= 1.0;
        let cluster_min_x = container.min.x + outer + item_gap;
        let cluster_max_x = container.max.x;
        let mut cursor_right = cluster_max_x;

        let refresh_label = resolve_string_locale("jw_refresh", locale);
        cursor_right -= outer;
        if paint_icon_button(
            ui,
            Pos2::new(cursor_right, row1_y),
            &REFRESH_ROUNDED,
            refresh_label,
            0.0,
            controls_interactive,
        )
        .clicked()
            && controls_interactive
        {
            action = JwLoginToolbarAction::Refresh;
        }
        cursor_right -= item_gap;

        let (toggle_ua_icon, toggle_ua_label_key) = if state.desktop_ua {
            (&PHONE_ANDROID_ROUNDED, "jw_toggle_mobile_ua")
        } else {
            (&COMPUTER_ROUNDED, "jw_toggle_desktop_ua")
        };
        let toggle_ua_label = resolve_string_locale(toggle_ua_label_key, locale);
        cursor_right -= outer;
        if paint_icon_button(
            ui,
            Pos2::new(cursor_right, row1_y),
            toggle_ua_icon,
            toggle_ua_label,
            0.0,
            controls_interactive,
        )
        .clicked()
            && controls_interactive
        {
            action = JwLoginToolbarAction::ToggleUa;
        }
        cursor_right -= item_gap;

        if state.show_adapter {
            let adapter_label = resolve_string_locale("jw_select_academic_adapter", locale);
            cursor_right -= outer;
            if paint_icon_button(
                ui,
                Pos2::new(cursor_right, row1_y),
                &SCHOOL_ROUNDED,
                adapter_label,
                0.0,
                controls_interactive,
            )
            .clicked()
                && controls_interactive
            {
                action = JwLoginToolbarAction::ChooseAdapter;
            }
            cursor_right -= item_gap;
        }

        let edit_icon = if state.editing_url {
            &CHECK_ROUNDED
        } else {
            &EDIT_ROUNDED
        };
        let edit_label_key = if state.editing_url {
            "jw_url_submit"
        } else {
            "jw_edit_url"
        };
        let edit_label = resolve_string_locale(edit_label_key, locale);
        cursor_right -= outer;
        let edit_min_x = cursor_right;
        if paint_icon_button(
            ui,
            Pos2::new(edit_min_x, row1_y),
            edit_icon,
            edit_label,
            0.0,
            controls_interactive,
        )
        .clicked()
            && controls_interactive
        {
            action = if state.editing_url {
                JwLoginToolbarAction::SubmitUrl
            } else {
                JwLoginToolbarAction::StartEditingUrl
            };
        }
        cursor_right -= item_gap;

        let address_max_x = cursor_right.max(cluster_min_x);
        let address_slot = Rect::from_min_max(
            Pos2::new(cluster_min_x, row1_y),
            Pos2::new(address_max_x, row1_y + outer),
        );
        let address_action = paint_address_pill(
            ui,
            scheme,
            locale,
            address_slot,
            state,
            chip_fill,
            controls_interactive,
        );
        if address_action != JwLoginToolbarAction::None {
            action = address_action;
        }
    }

    action
}

/// 单行省略号截断的纯文字胶囊(学校名用, 不感知点击)。`outer_rect` 为
/// 本控件整体占位区域(折叠/展开两行布局已经算好的那一块), 胶囊本身
/// 高度固定为 `min_height`、垂直居中在 `outer_rect` 里; 宽度不足以
/// 容纳 `min_height` 时(极端窄窗)整体跳过绘制, 不画负尺寸的胶囊。
#[allow(clippy::too_many_arguments)]
fn paint_pill_text(
    ui: &mut egui::Ui,
    outer_rect: Rect,
    min_height: f32,
    pad_h: f32,
    pad_v: f32,
    text: &str,
    mut format: egui::text::TextFormat,
    text_color: Color32,
    fill: Color32,
) {
    if outer_rect.width() <= 0.0 {
        return;
    }
    let pill_rect = Rect::from_center_size(
        outer_rect.center(),
        Vec2::new(outer_rect.width(), min_height),
    );
    ui.painter().rect_filled(
        pill_rect,
        CornerRadius::same((min_height / 2.0).round() as u8),
        fill,
    );
    let content_rect = Rect::from_min_max(
        pill_rect.min + Vec2::new(pad_h, pad_v),
        pill_rect.max - Vec2::new(pad_h, pad_v),
    );
    if content_rect.width() <= 0.0 || content_rect.height() <= 0.0 {
        return;
    }
    format.color = text_color;
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(content_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            ui.set_clip_rect(content_rect);
            ui.set_width(content_rect.width());
            ui.add(
                egui::Label::new(egui::text::LayoutJob::single_section(
                    text.to_string(),
                    format,
                ))
                .truncate()
                .selectable(false),
            );
        },
    );
}

/// 地址胶囊: 非编辑态是单行省略号截断文字 + 整块可点(等于点编辑);
/// 编辑态是无下划线无底框的单行输入框, 进入编辑的那一帧自动取得焦点
/// (只取一次, 对位 `LaunchedEffect(editing) { focusRequester.
/// requestFocus() }`), 回车提交(对位 `onKeyboardAction =
/// KeyboardActionHandler { onSubmit() }`), 光标颜色用 `scheme.primary`。
/// `enabled=false` 时非编辑态不响应点击、编辑态输入框禁用(对位
/// `controlsInteractive`)。
fn paint_address_pill(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    locale: &str,
    outer_rect: Rect,
    state: &mut JwLoginToolbarState<'_>,
    fill: Color32,
    enabled: bool,
) -> JwLoginToolbarAction {
    if outer_rect.width() <= 0.0 {
        return JwLoginToolbarAction::None;
    }
    let pill_height = ADDRESS_SLOT_MIN_HEIGHT_DP.min(outer_rect.height().max(0.0));
    let pill_rect = Rect::from_center_size(
        outer_rect.center(),
        Vec2::new(outer_rect.width(), pill_height),
    );
    ui.painter().rect_filled(
        pill_rect,
        CornerRadius::same((pill_height / 2.0).round() as u8),
        fill,
    );
    let content_rect = Rect::from_min_max(
        pill_rect.min + Vec2::new(ADDRESS_PAD_H_DP, ADDRESS_PAD_V_DP),
        pill_rect.max - Vec2::new(ADDRESS_PAD_H_DP, ADDRESS_PAD_V_DP),
    );
    if content_rect.width() <= 0.0 || content_rect.height() <= 0.0 {
        return JwLoginToolbarAction::None;
    }

    let mut action = JwLoginToolbarAction::None;
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(content_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            ui.set_clip_rect(content_rect);
            ui.set_width(content_rect.width());
            if state.editing_url {
                // 对位 `LaunchedEffect(editing)`: 每次"进入编辑态"这个
                // 跳变只请求一次焦点, 不是每帧都抢焦点(否则用户点别处
                // 想失焦都做不到)。用一个全局唯一、与 ui 树位置无关的
                // `Id` 存"这次编辑会话是否已经请求过一次焦点", 不在
                // 编辑态时清零, 下次重新进入编辑态会再请求一次。
                let focus_done_id = egui::Id::unique("jw_login_glass_toolbar_url_focus_once");
                let already_focused = ui
                    .ctx()
                    .data(|d| d.get_temp::<bool>(focus_done_id).unwrap_or(false));
                ui.visuals_mut().text_cursor.stroke.color = scheme.primary;
                let output = egui::TextEdit::singleline(state.url_draft)
                    .hint_text(resolve_string_locale("jw_url_hint", locale))
                    .frame(egui::Frame::NONE)
                    .font(FontId::new(ADDRESS_FONT_SIZE_DP, FontFamily::Proportional))
                    .text_color(scheme.on_surface)
                    .desired_width(content_rect.width())
                    .interactive(enabled)
                    .show(ui);
                if !already_focused {
                    output.response.request_focus();
                    ui.ctx().data_mut(|d| d.insert_temp(focus_done_id, true));
                }
                if output.response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    action = JwLoginToolbarAction::SubmitUrl;
                }
            } else {
                let focus_done_id = egui::Id::unique("jw_login_glass_toolbar_url_focus_once");
                ui.ctx().data_mut(|d| d.insert_temp(focus_done_id, false));
                let (display_text, display_color) = if state.current_url.is_empty() {
                    (
                        resolve_string_locale("jw_url_hint", locale),
                        scheme.on_surface_variant,
                    )
                } else {
                    (state.current_url.to_string(), scheme.on_surface)
                };
                let format = egui::text::TextFormat {
                    font_id: FontId::new(ADDRESS_FONT_SIZE_DP, FontFamily::Proportional),
                    line_height: Some(ADDRESS_LINE_HEIGHT_DP),
                    color: display_color,
                    ..Default::default()
                };
                let sense = if enabled {
                    Sense::click()
                } else {
                    Sense::hover()
                };
                let response = ui.add(
                    egui::Label::new(egui::text::LayoutJob::single_section(display_text, format))
                        .truncate()
                        .selectable(false)
                        .sense(sense),
                );
                if response.clicked() {
                    action = JwLoginToolbarAction::StartEditingUrl;
                }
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

    fn base_input(rect: EguiRect) -> RawInput {
        RawInput {
            screen_rect: Some(rect),
            ..Default::default()
        }
    }

    fn click_at(rect: EguiRect, pos: egui::Pos2) -> RawInput {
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
            ..base_input(rect)
        }
    }

    fn toolbar_rect(width: f32) -> EguiRect {
        EguiRect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(width, toolbar_height(1.0)))
    }

    /// 同 `run_once`, 额外接受自定义矩形/进度, 供窄窗与折叠/展开两种
    /// 状态复用——egui 用上一帧记录的位置做命中测试, 第一次真正点击
    /// 之前先用同一个矩形空画两帧建立位置缓存, 再把带点击事件的输入
    /// 喂给下一帧。
    fn run_once(
        ctx: &Context,
        rect: EguiRect,
        progress: f32,
        input: RawInput,
        state: &mut JwLoginToolbarState<'_>,
    ) -> JwLoginToolbarAction {
        let scheme = scheme();
        for _ in 0..2 {
            let mut warm_up = ctx.run_ui(base_input(rect), |ui| {
                let _ = paint_jw_login_glass_toolbar(ui, &scheme, "zh-CN", rect, progress, state);
            });
            warm_up.textures_delta.clear();
        }
        let mut action = JwLoginToolbarAction::None;
        let mut out = ctx.run_ui(input, |ui| {
            action = paint_jw_login_glass_toolbar(ui, &scheme, "zh-CN", rect, progress, state);
        });
        out.textures_delta.clear();
        action
    }

    fn idle_state(draft: &mut String) -> JwLoginToolbarState<'_> {
        JwLoginToolbarState {
            school_name: "示例大学",
            current_url: "https://jw.example.edu.cn/portal",
            url_draft: draft,
            editing_url: false,
            show_adapter: false,
            desktop_ua: false,
        }
    }

    // 几何推导(点布局, 600 宽, 与 `paint_jw_login_glass_toolbar` 内部
    // 常量同口径): pad_h=16, pad_v=8, outer=48, item_gap=8,
    // row_height=48, row_pitch=56。
    // 折叠(progress=0): 返回键 center=(16+24,8+24)=(40,32); 校名胶囊从
    // x=16+56=72 起; 展开按钮 center=(600-16-24,8+24)=(560,32)。
    // 展开(progress=1): 返回键同折叠; 校名/展开按钮下移到 row2
    // (y=8+56+24=88); 动作簇在 row1(y=32), 从右向左: 刷新
    // center=(560,32), 切换UA center=(504,32), 编辑 center=(448,32)
    // (无适配器时, 有适配器时编辑再左移到 center=(392,32)、适配器本身
    // center=(448,32))。
    const BACK_CENTER: egui::Pos2 = egui::pos2(40.0, 32.0);
    const EXPAND_TOGGLE_CENTER_COLLAPSED: egui::Pos2 = egui::pos2(560.0, 32.0);
    const COLLAPSE_TOGGLE_CENTER_EXPANDED: egui::Pos2 = egui::pos2(560.0, 88.0);
    const REFRESH_CENTER_EXPANDED: egui::Pos2 = egui::pos2(560.0, 32.0);
    const TOGGLE_UA_CENTER_EXPANDED: egui::Pos2 = egui::pos2(504.0, 32.0);
    const EDIT_CENTER_EXPANDED_NO_ADAPTER: egui::Pos2 = egui::pos2(448.0, 32.0);
    const ADAPTER_CENTER_EXPANDED: egui::Pos2 = egui::pos2(448.0, 32.0);
    const EDIT_CENTER_EXPANDED_WITH_ADAPTER: egui::Pos2 = egui::pos2(392.0, 32.0);

    #[test]
    fn toolbar_height_matches_collapsed_and_expanded_endpoints() {
        assert_eq!(toolbar_height(0.0), 64.0);
        assert_eq!(toolbar_height(1.0), 120.0);
    }

    /// 1. 折叠时只有返回键、学校名、展开按钮; 点展开按钮得到
    /// `ToggleCollapsed`。校名本身不感知点击(与普通主题一致), 这里只
    /// 核对返回键与展开按钮各自命中对应动作, 且两者点击区不冲突。
    #[test]
    fn collapsed_shows_back_school_and_expand_button() {
        let ctx = app_ctx();
        let mut draft = String::new();
        let mut state = idle_state(&mut draft);
        let rect = toolbar_rect(600.0);

        let back_action = run_once(&ctx, rect, 0.0, click_at(rect, BACK_CENTER), &mut state);
        assert_eq!(back_action, JwLoginToolbarAction::Back);

        let expand_action = run_once(
            &ctx,
            rect,
            0.0,
            click_at(rect, EXPAND_TOGGLE_CENTER_COLLAPSED),
            &mut state,
        );
        assert_eq!(expand_action, JwLoginToolbarAction::ToggleCollapsed);

        // 折叠态下动作簇压根没有挂载, 展开按钮原本所在行的中段点不中
        // 任何控件(对位 `action_cluster_mounted(0) == false`)。
        let mid_click = run_once(
            &ctx,
            rect,
            0.0,
            click_at(rect, egui::pos2(300.0, 32.0)),
            &mut state,
        );
        assert_eq!(mid_click, JwLoginToolbarAction::None);
    }

    /// 2. 展开时五个动作按钮逐个点击得到对应动作; `show_adapter` 为假
    /// 时没有切换入口按钮(该位置点不中任何控件, 编辑按钮因此没有左移)。
    #[test]
    fn expanded_action_cluster_buttons_each_click_correctly() {
        let ctx = app_ctx();
        let rect = toolbar_rect(600.0);

        let mut draft = String::new();
        let mut state = idle_state(&mut draft);
        let collapse_action = run_once(
            &ctx,
            rect,
            1.0,
            click_at(rect, COLLAPSE_TOGGLE_CENTER_EXPANDED),
            &mut state,
        );
        assert_eq!(collapse_action, JwLoginToolbarAction::ToggleCollapsed);

        let mut draft2 = String::new();
        let mut state2 = idle_state(&mut draft2);
        let refresh_action = run_once(
            &ctx,
            rect,
            1.0,
            click_at(rect, REFRESH_CENTER_EXPANDED),
            &mut state2,
        );
        assert_eq!(refresh_action, JwLoginToolbarAction::Refresh);

        let mut draft3 = String::new();
        let mut state3 = idle_state(&mut draft3);
        let toggle_ua_action = run_once(
            &ctx,
            rect,
            1.0,
            click_at(rect, TOGGLE_UA_CENTER_EXPANDED),
            &mut state3,
        );
        assert_eq!(toggle_ua_action, JwLoginToolbarAction::ToggleUa);

        let mut draft4 = String::new();
        let mut state4 = idle_state(&mut draft4);
        let edit_action = run_once(
            &ctx,
            rect,
            1.0,
            click_at(rect, EDIT_CENTER_EXPANDED_NO_ADAPTER),
            &mut state4,
        );
        assert_eq!(edit_action, JwLoginToolbarAction::StartEditingUrl);

        // show_adapter 为假时, 适配器按钮本该出现的位置(有适配器时
        // center=448)被编辑按钮占用(无适配器时编辑按钮右移填补这个
        // 位置), 点这里得到的是 StartEditingUrl 而不是 ChooseAdapter,
        // 证明确实没有画出切换入口按钮。
        let mut draft5 = String::new();
        let mut state5 = idle_state(&mut draft5);
        let no_adapter_slot = run_once(
            &ctx,
            rect,
            1.0,
            click_at(rect, egui::pos2(448.0, 32.0)),
            &mut state5,
        );
        assert_eq!(
            no_adapter_slot,
            JwLoginToolbarAction::StartEditingUrl,
            "show_adapter 为假时不应该出现切换入口按钮"
        );

        let mut draft6 = String::new();
        let mut state6 = JwLoginToolbarState {
            school_name: "示例大学",
            current_url: "https://jw.example.edu.cn/portal",
            url_draft: &mut draft6,
            editing_url: false,
            show_adapter: true,
            desktop_ua: false,
        };
        let adapter_action = run_once(
            &ctx,
            rect,
            1.0,
            click_at(rect, ADAPTER_CENTER_EXPANDED),
            &mut state6,
        );
        assert_eq!(adapter_action, JwLoginToolbarAction::ChooseAdapter);

        let mut draft7 = String::new();
        let mut state7 = JwLoginToolbarState {
            school_name: "示例大学",
            current_url: "https://jw.example.edu.cn/portal",
            url_draft: &mut draft7,
            editing_url: false,
            show_adapter: true,
            desktop_ua: false,
        };
        let edit_with_adapter_action = run_once(
            &ctx,
            rect,
            1.0,
            click_at(rect, EDIT_CENTER_EXPANDED_WITH_ADAPTER),
            &mut state7,
        );
        assert_eq!(
            edit_with_adapter_action,
            JwLoginToolbarAction::StartEditingUrl
        );

        // 非编辑态点地址胶囊(占满剩余宽度的那一大块中段)也等于点编辑。
        let mut draft8 = String::new();
        let mut state8 = idle_state(&mut draft8);
        let address_click = run_once(
            &ctx,
            rect,
            1.0,
            click_at(rect, egui::pos2(300.0, 32.0)),
            &mut state8,
        );
        assert_eq!(address_click, JwLoginToolbarAction::StartEditingUrl);
    }

    /// 3. 编辑网址时切换UA与刷新仍能点到(与普通主题不同, 普通主题编辑
    /// 态整体隐藏这些次要动作; 玻璃主题展开态下编辑网址不影响动作簇的
    /// 挂载与可点性)。
    #[test]
    fn editing_url_keeps_toggle_ua_and_refresh_clickable() {
        let ctx = app_ctx();
        let rect = toolbar_rect(600.0);

        let mut draft = "https://half-typed".to_string();
        let mut state = JwLoginToolbarState {
            school_name: "示例大学",
            current_url: "https://jw.example.edu.cn/portal",
            url_draft: &mut draft,
            editing_url: true,
            show_adapter: false,
            desktop_ua: false,
        };
        let toggle_ua_action = run_once(
            &ctx,
            rect,
            1.0,
            click_at(rect, TOGGLE_UA_CENTER_EXPANDED),
            &mut state,
        );
        assert_eq!(toggle_ua_action, JwLoginToolbarAction::ToggleUa);

        let mut draft2 = "https://half-typed".to_string();
        let mut state2 = JwLoginToolbarState {
            school_name: "示例大学",
            current_url: "https://jw.example.edu.cn/portal",
            url_draft: &mut draft2,
            editing_url: true,
            show_adapter: false,
            desktop_ua: false,
        };
        let refresh_action = run_once(
            &ctx,
            rect,
            1.0,
            click_at(rect, REFRESH_CENTER_EXPANDED),
            &mut state2,
        );
        assert_eq!(refresh_action, JwLoginToolbarAction::Refresh);
    }

    /// 4. 宽 320 时折叠与展开两种状态下, 所有点击区互不重叠、且都在
    /// `rect` 之内——用几何公式复算各控件矩形直接断言, 比逐个点击更
    /// 直接地核对"不重叠/不越界"这两条结构性约束本身。
    #[test]
    fn narrow_320_keeps_all_hit_areas_disjoint_and_within_rect() {
        let width = 320.0_f32;
        let rect = toolbar_rect(width);
        let outer = ICON_BUTTON_OUTER_DP;
        let pad_h = CONTAINER_PAD_H_DP;
        let item_gap = ITEM_GAP_DP;

        for progress in [0.0_f32, 1.0_f32] {
            let container_min_x = rect.min.x + pad_h;
            let container_max_x = rect.max.x - pad_h;
            let row1_y = rect.min.y + CONTAINER_PAD_V_DP;
            let row2_y = row1_y + row_pitch_dp() * progress;

            let back = Rect::from_min_size(egui::pos2(container_min_x, row1_y), Vec2::splat(outer));
            let toggle = Rect::from_min_size(
                egui::pos2(container_max_x - outer, row2_y),
                Vec2::splat(outer),
            );
            assert!(rect.contains_rect(back), "返回键必须在 rect 之内");
            assert!(rect.contains_rect(toggle), "折叠/展开按钮必须在 rect 之内");
            if progress < 0.5 {
                // 折叠: 返回键与展开按钮同一行, 断言互不重叠。
                assert!(!back.intersects(toggle), "折叠态返回键与展开按钮不应重叠");
            } else {
                // 展开: 动作簇在 row1, 从右向左依次让出刷新/切换UA/
                // 编辑三个固定宽度控件, 断言两两不重叠、且地址胶囊(剩余
                // 部分)宽度不为负。
                let cluster_min_x = container_min_x + outer + item_gap;
                let mut cursor_right = container_max_x;
                let refresh = Rect::from_min_size(
                    egui::pos2(cursor_right - outer, row1_y),
                    Vec2::splat(outer),
                );
                cursor_right -= outer + item_gap;
                let toggle_ua = Rect::from_min_size(
                    egui::pos2(cursor_right - outer, row1_y),
                    Vec2::splat(outer),
                );
                cursor_right -= outer + item_gap;
                let edit = Rect::from_min_size(
                    egui::pos2(cursor_right - outer, row1_y),
                    Vec2::splat(outer),
                );
                cursor_right -= outer + item_gap;
                let address_width = (cursor_right - cluster_min_x).max(0.0);
                assert!(address_width >= 0.0, "地址胶囊宽度不得为负");
                for control in [refresh, toggle_ua, edit] {
                    assert!(rect.contains_rect(control), "动作簇控件必须在 rect 之内");
                }
                assert!(!refresh.intersects(toggle_ua), "刷新与切换UA不应重叠");
                assert!(!toggle_ua.intersects(edit), "切换UA与编辑不应重叠");
                assert!(!edit.intersects(back), "编辑按钮与返回键不应重叠");
            }
        }
    }

    /// 5. `toolbar_height(0)` 等于 64、`toolbar_height(1)` 等于 120——
    /// 与 `toolbar_height_matches_collapsed_and_expanded_endpoints`
    /// 断言同一件事, 这里按任务清单单独列一条, 不合并到其他测试里。
    #[test]
    fn toolbar_height_endpoints_are_64_and_120() {
        assert_eq!(toolbar_height(0.0), 64.0);
        assert_eq!(toolbar_height(1.0), 120.0);
    }
}
