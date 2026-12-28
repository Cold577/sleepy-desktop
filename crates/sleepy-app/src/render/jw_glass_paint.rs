//! 批五: 教务登录页液态玻璃抓取条 — 工具条零动画端点静态绘制 (render-1)。
//! 对位 `JwImportGlassChrome.kt:400-564`(`JwImportGlassToolbar`, 经典玻璃分支
//! `glasmioChromeEnabled()==false`)与 `:712-769`(`JwImportGlassIconButton`
//! 经典分支: 外框 48dp / 内圆 44dp / 图标 22dp)。
//!
//! 本批范围边界(报告记录):
//! - 只画 `expandProgress ∈ {0, 1}` 两个静态端点(对应折叠/展开, 取自批四
//!   弹簧目标值, 不做插值中间帧), 不接鼠标事件、不画底部提示条(批六)、
//!   不接页面入口(批八)。
//! - 行高/行距/容器内距/图标按钮尺寸均取源码经典分支字面值, 颜色角色
//!   对照 `colors.onSurface`/`onSurfaceVariant` 落到既有
//!   `WakeUpColorScheme` 字段, 不新增色板字段。
//! - 展开态动作簇(地址栏/编辑/适配器/切换UA/刷新五个控件)在本批先整体
//!   画成一个占位容器矩形(`action_cluster`), 具体各控件的内部几何留给
//!   后续批次按需细化(当前台账只要求"零动画基准截图"与关键控件矩形
//!   数值快照, 未要求本批把动作簇内部逐控件拆开)。

use egui::{Color32, CornerRadius, Pos2, Rect, Vec2};

use crate::theme::palette::WakeUpColorScheme;

/// `JwImportGlassChrome.kt:421` `rowHeight = 48.dp`。
pub const ROW_HEIGHT_DP: f32 = 48.0;
/// `JwImportGlassChrome.kt:422` `rowGap = 8.dp`。
pub const ROW_GAP_DP: f32 = 8.0;
/// `JwImportGlassChrome.kt:423` `itemGap = 8.dp`。
pub const ITEM_GAP_DP: f32 = 8.0;
/// `JwImportGlassChrome.kt:432` `.padding(horizontal = 16.dp, vertical = 8.dp)`。
pub const CONTAINER_PAD_H_DP: f32 = 16.0;
pub const CONTAINER_PAD_V_DP: f32 = 8.0;
/// `JwImportGlassChrome.kt:742` 经典分支 `Box(...).size(48.dp)`。
pub const ICON_BUTTON_OUTER_DP: f32 = 48.0;
/// `JwImportGlassChrome.kt:753` 经典分支内圆 `Modifier.size(44.dp)`。
pub const ICON_BUTTON_INNER_DP: f32 = 44.0;
/// `JwImportGlassChrome.kt:764` `Icon(...).size(22.dp)`。
pub const ICON_SIZE_DP: f32 = 22.0;

/// 工具条零动画端点(对位批四弹簧目标值 0f/1f, 本批不画中间插值帧)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JwGlassToolbarEndpoint {
    /// `effectiveCollapsed == true` → `expandProgress == 0`。
    Collapsed,
    /// `effectiveCollapsed == false` → `expandProgress == 1`。
    Expanded,
}

/// `JwImportGlassChrome.kt:425`
/// `totalHeight = rowHeight + (rowHeight + rowGap) * expandProgress.coerceAtLeast(0f)`,
/// 端点取值代入后的闭式结果(dp 域, 未乘 density)。
pub fn total_height_dp(endpoint: JwGlassToolbarEndpoint) -> f32 {
    match endpoint {
        JwGlassToolbarEndpoint::Collapsed => ROW_HEIGHT_DP,
        JwGlassToolbarEndpoint::Expanded => ROW_HEIGHT_DP + (ROW_HEIGHT_DP + ROW_GAP_DP),
    }
}

/// 本帧绘制产出的关键控件矩形(像素域, 供单元测试做数值快照断言,
/// 类比 `float_host.rs` 测试风格, 不做像素级截图比较)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JwGlassToolbarRects {
    /// `JwImportGlassChrome.kt:429-437` 内容容器(已减去 16/8dp 内距)。
    pub container: Rect,
    /// `JwImportGlassChrome.kt:439-446` Back 按钮, 始终锚定左上角。
    pub back_button: Rect,
    /// `JwImportGlassChrome.kt:449-526` 展开态动作簇外框, 折叠态为 `None`
    /// (对位 `if (expandProgress > 0.01f)`, 端点态只会取 0 或 1, 无需容差)。
    pub action_cluster: Option<Rect>,
    /// `JwImportGlassChrome.kt:529-559` 第二行校名 Chip。
    pub school_chip: Rect,
    /// `JwImportGlassChrome.kt:552-558` 第二行折叠/展开切换按钮, 锚定右侧。
    pub toggle_button: Rect,
}

/// 绘制工具条零动画端点态, 返回关键控件矩形供调用方/测试读取。
///
/// `density` 为 dp→px 换算密度(对位 Compose `LocalDensity`); `school_name`
/// 为校名 Chip 文案(`JwImportSchoolNameChip` 经典分支, 文案角色
/// `colors.onSurface`, `titleSmall` 字号留给后续批次接入排版系统,
/// 本批先用默认字号绘制文案占位, 不影响矩形几何断言)。
/// `glass` 只影响底板填色(经典/玻璃两分支, 几何不变, 对照
/// `jw_import_capture_bar.rs` 既有惯例)。
pub fn paint_jw_glass_toolbar(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    endpoint: JwGlassToolbarEndpoint,
    density: f32,
    school_name: &str,
    glass: bool,
) -> JwGlassToolbarRects {
    let avail = ui.max_rect();
    let pad_h = CONTAINER_PAD_H_DP * density;
    let pad_v = CONTAINER_PAD_V_DP * density;
    let height = total_height_dp(endpoint) * density;
    let container = Rect::from_min_size(
        avail.min + Vec2::new(pad_h, pad_v),
        Vec2::new((avail.width() - pad_h * 2.0).max(0.0), height),
    );

    let outer = ICON_BUTTON_OUTER_DP * density;
    let inner = ICON_BUTTON_INNER_DP * density;
    let icon = ICON_SIZE_DP * density;
    let item_gap = ITEM_GAP_DP * density;
    let row_pitch = (ROW_HEIGHT_DP + ROW_GAP_DP) * density;

    // Row1: `JwImportGlassChrome.kt:439-446` Back 按钮始终贴容器左上角。
    let back_button = Rect::from_min_size(container.min, Vec2::splat(outer));

    // `JwImportGlassChrome.kt:449` `if (expandProgress > 0.01f)`, 端点态
    // 只取 0 或 1, Collapsed 不画, Expanded 画; `:457`
    // `padding(start = rowHeight + itemGap)`。
    let action_cluster = match endpoint {
        JwGlassToolbarEndpoint::Expanded => {
            let start_x = container.min.x + outer + item_gap;
            Some(Rect::from_min_size(
                Pos2::new(start_x, container.min.y),
                Vec2::new((container.max.x - start_x).max(0.0), outer),
            ))
        }
        JwGlassToolbarEndpoint::Collapsed => None,
    };

    // Row2: `:528` `translationY = rowPitchPx * expandProgress`, 端点取值。
    let progress = match endpoint {
        JwGlassToolbarEndpoint::Collapsed => 0.0_f32,
        JwGlassToolbarEndpoint::Expanded => 1.0_f32,
    };
    let row2_y = container.min.y + row_pitch * progress;

    // `:552-558` 切换按钮贴行尾(经典分支仍是 48dp 图标按钮外框)。
    let toggle_button = Rect::from_min_size(
        Pos2::new(container.max.x - outer, row2_y),
        Vec2::splat(outer),
    );
    // `:530-538` 校名 Chip 占据 `weight(1f)` 的剩余宽度, 与切换按钮间隔
    // `itemGap`(`Arrangement.spacedBy(itemGap)`)。
    let school_chip = Rect::from_min_size(
        Pos2::new(container.min.x, row2_y),
        Vec2::new(
            (toggle_button.min.x - item_gap - container.min.x).max(0.0),
            outer,
        ),
    );

    let on_surface = scheme.on_surface;
    // 经典/玻璃两分支底板色不同(对照既有 jw_import_capture_bar.rs 的
    // "玻璃态容器底色换成半透明 surface_container_high" 惯例, 不新增色板
    // 字段), 保证两分支绘制帧不逐图元相同(D1)。
    let chip_fill = if glass {
        scheme.surface_container_high.gamma_multiply(0.92)
    } else {
        scheme.surface_container
    };
    let painter = ui.painter();

    painter.rect_filled(
        back_button,
        CornerRadius::same((inner / 2.0).round() as u8),
        chip_fill,
    );
    if let Some(cluster) = action_cluster {
        painter.rect_filled(cluster, CornerRadius::same(2), Color32::TRANSPARENT);
    }
    painter.rect_filled(
        school_chip,
        CornerRadius::same((outer / 2.0).round() as u8),
        chip_fill,
    );
    painter.rect_filled(
        toggle_button,
        CornerRadius::same((inner / 2.0).round() as u8),
        chip_fill,
    );
    painter.text(
        school_chip.left_center() + Vec2::new(12.0 * density, 0.0),
        egui::Align2::LEFT_CENTER,
        school_name,
        egui::FontId::proportional((14.0 * density).max(1.0)),
        on_surface,
    );
    let _ = icon;

    JwGlassToolbarRects {
        container,
        back_button,
        action_cluster,
        school_chip,
        toggle_button,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scheme() -> WakeUpColorScheme {
        crate::theme::palette::light_scheme()
    }

    fn app_ctx() -> egui::Context {
        let ctx = egui::Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        ctx
    }

    fn base_input() -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 240.0),
            )),
            ..Default::default()
        }
    }

    fn paint(endpoint: JwGlassToolbarEndpoint) -> JwGlassToolbarRects {
        let ctx = app_ctx();
        let scheme = scheme();
        let mut rects = None;
        let mut out = ctx.run_ui(base_input(), |ui| {
            rects = Some(paint_jw_glass_toolbar(
                ui,
                &scheme,
                endpoint,
                1.0,
                "某某大学",
                false,
            ));
        });
        out.textures_delta.clear();
        rects.expect("应产出矩形快照")
    }

    #[test]
    fn total_height_matches_endpoints() {
        assert_eq!(total_height_dp(JwGlassToolbarEndpoint::Collapsed), 48.0);
        assert_eq!(total_height_dp(JwGlassToolbarEndpoint::Expanded), 104.0);
    }

    #[test]
    fn collapsed_endpoint_has_no_action_cluster_and_row2_unshifted() {
        let rects = paint(JwGlassToolbarEndpoint::Collapsed);
        assert!(rects.action_cluster.is_none());
        assert_eq!(rects.container.height(), 48.0);
        assert_eq!(rects.back_button.min, rects.container.min);
        assert_eq!(rects.back_button.width(), 48.0);
        // Row2(校名/切换按钮)未下移: y == container.min.y。
        assert_eq!(rects.school_chip.min.y, rects.container.min.y);
        assert_eq!(rects.toggle_button.min.y, rects.container.min.y);
    }

    #[test]
    fn expanded_endpoint_has_action_cluster_and_row2_shifted_by_row_pitch() {
        let rects = paint(JwGlassToolbarEndpoint::Expanded);
        let cluster = rects.action_cluster.expect("展开态应有动作簇");
        // `:457 padding(start = rowHeight + itemGap)` → 56dp(density=1)。
        assert_eq!(cluster.min.x, rects.container.min.x + 48.0 + 8.0);
        assert_eq!(rects.container.height(), 104.0);
        // row_pitch = (48+8)dp = 56dp, progress=1 → row2 下移 56px。
        let expected_row2_y = rects.container.min.y + 56.0;
        assert_eq!(rects.school_chip.min.y, expected_row2_y);
        assert_eq!(rects.toggle_button.min.y, expected_row2_y);
        // 切换按钮贴右边, 校名 Chip 填满剩余宽度并留 8dp 间隔。
        assert_eq!(rects.toggle_button.max.x, rects.container.max.x);
        assert_eq!(rects.school_chip.max.x, rects.toggle_button.min.x - 8.0);
    }
}
