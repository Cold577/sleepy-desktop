//! render-1 新增组件: 可展开分组卡容器(SettingsCard, SettingsCards.kt:82-152)
//! + 通用展开/收起交互几何(AccordionControls.kt 全文件)。
//!
//! 基线证据(冻结 b356e2349):
//! - AccordionControls.kt:58-71 accordionSpatialSpec/accordionEffectsSpec:
//!   LiquidGlass(含 glasmio) spring(dampingRatio=1, stiffness=380) + tween(180);
//!   classic 走 MaterialTheme.motionScheme 默认档(未固定数值, 记 None);
//! - :74-90 AccordionChevron: Icon size 24dp, rotate 0↔180;
//! - :92-127 AccordionIconButton: 非 LiquidGlass 走 GlassIconButton size 48dp
//!   内嵌 24dp chevron 旋转; LiquidGlass(非 glasmio 由 UiStyle 判定, 本文件口径
//!   用 SettingsStyle.is_glasmio 近似 Glasmio 分支, LiquidGlass 非 glasmio 仍走
//!   同一 GlassIconButton 48dp 分支, 只有 glasmio chrome 走
//!   GlasmioPlainDisclosureButton, 无固定像素尺寸, 记未钉死);
//! - :174-207 AccordionHeader: Row heightIn(min=48dp),
//!   contentPadding 默认 horizontal=16/vertical=8;
//! - SettingsCards.kt:82-152 SettingsCard: glasmio 分支委托
//!   SettingsGroupedList+SettingsPreferenceEntry(trailing SfIcon
//!   chevron.up/chevron.down, Modifier.size(22dp), icon size=17dp,
//!   图标按展开态切换符号、不旋转); classic/LiquidGlass 分支共用
//!   AccordionHeader + AccordionContent, 卡形 classic=SleepyTheme.shapes.large
//!   16dp / LiquidGlass=FlClashGlassShape(26f)(单点 =
//!   screens::mine::settings::layout::LIQUID_GLASS_CARD_CORNER_DP);
//!   展开内容 padding start/end=cardInset(16) top=headerGap(8) bottom=cardInset(16)
//!   (:140-145); glasmio 展开内容无额外 padding, 由内部行自行处理(:115-117)。
//!
//! 本批(B03)只落组件几何与状态机纯函数, 不接入任何页面、不碰 main.rs、不碰 golden
//! (FIX_PLAN B03: "新增测试: 组件单测; 不碰 golden")。接入由后续批次(C07f/C09b 等)完成。

use crate::screens::mine::settings::layout::{
    SettingsStyle, GLASMIO_MEDIUM_CORNER_DP, LIQUID_GLASS_CARD_CORNER_DP, MIN_ROW_HEIGHT_DP,
};
use crate::theme::shape::{corner_radius, ShapeToken};

/// 可展开分组卡的三种容器形态(FIX_PLAN B03 验收①)。
/// Classic 与 LiquidGlass(非 glasmio)在安卓源码里走同一段 Compose 分支,
/// 仅卡形圆角不同; Glasmio 走完全不同的 SettingsGroupedList 委托分支。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardStyle {
    Classic,
    LiquidGlass,
    Glasmio,
}

impl CardStyle {
    /// 从既有的 SettingsStyle(liquid_glass + glass_host_present)解析三态。
    /// SettingsStyle.is_glasmio() 语义等价于 Android 侧 isGlasmioSettings
    /// (SettingsLayout.kt:75-76), 本文件复用同一单点, 不重复定义判据。
    pub fn resolve(style: SettingsStyle) -> Self {
        if style.is_glasmio() {
            CardStyle::Glasmio
        } else if style.liquid_glass {
            CardStyle::LiquidGlass
        } else {
            CardStyle::Classic
        }
    }

    /// LocalUiStyle.current == LiquidGlass 判据(AccordionControls.kt:61,70):
    /// Glasmio 是 LiquidGlass 的子态, 两者共享同一套动效常量。
    pub const fn is_liquid_glass_family(self) -> bool {
        !matches!(self, CardStyle::Classic)
    }
}

/// 卡片圆角(dp)。Classic=16(SleepyShapes.large), LiquidGlass=26
/// (FlClashGlashShape(26f), 单点取 settings/layout 已锁常量),
/// Glasmio=26(groupShape 走 glasmio medium, 数值相同但语义是分组形状而非卡形)。
pub fn card_corner_dp(style: CardStyle) -> f32 {
    match style {
        CardStyle::Classic => corner_radius(ShapeToken::Large),
        CardStyle::LiquidGlass => LIQUID_GLASS_CARD_CORNER_DP,
        CardStyle::Glasmio => GLASMIO_MEDIUM_CORNER_DP,
    }
}

/// 四边内边距(dp)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdgeInsetsDp {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl EdgeInsetsDp {
    pub const ZERO: Self = Self {
        left: 0.0,
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
    };
}

/// 展开内容区内边距(SettingsCards.kt:140-145 classic/LiquidGlass;
/// glasmio 分支内容自行处理, 本层不重复加 padding, :115-117)。
pub fn card_content_padding_dp(style: CardStyle) -> EdgeInsetsDp {
    match style {
        CardStyle::Glasmio => EdgeInsetsDp::ZERO,
        CardStyle::Classic | CardStyle::LiquidGlass => EdgeInsetsDp {
            left: 16.0,
            right: 16.0,
            top: 8.0,
            bottom: 16.0,
        },
    }
}

/// 头部行最小高度(dp)。classic/LiquidGlass 走 AccordionHeader heightIn(min=48dp)
/// (AccordionControls.kt:190); glasmio 走 SettingsPreferenceEntry 无描述档
/// minRowHeight=52dp(settings/layout::MIN_ROW_HEIGHT_DP, SettingsLayout.kt:72)。
pub fn header_min_height_dp(style: CardStyle) -> f32 {
    match style {
        CardStyle::Glasmio => MIN_ROW_HEIGHT_DP,
        CardStyle::Classic | CardStyle::LiquidGlass => 48.0,
    }
}

/// 头部行横向内边距(dp)。两条路径都是 16dp
/// (AccordionHeader 默认 contentPadding horizontal=16, AccordionControls.kt:180;
/// SettingsPreferenceEntry 非预内缩分支 horizontal=16, SettingsLayout.kt:482)。
pub const fn header_horizontal_padding_dp() -> f32 {
    16.0
}

/// 头部行纵向内边距(dp)。两条路径都是 8dp(AccordionHeader 默认 vertical=8;
/// glasmio 无描述/无内容档 preference_row_vertical_padding=8, settings/layout.rs)。
pub const fn header_vertical_padding_dp() -> f32 {
    8.0
}

/// 展开/收起切换的视觉呈现方式。
/// classic/LiquidGlass: 单一 chevron 图标旋转 0↔180(AccordionChevron)。
/// Glasmio: 两枚不同符号(chevron.up/chevron.down)按展开态二选一, 不旋转
/// (SettingsCards.kt:102-109)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ToggleAffordance {
    RotatingChevron { button_dp: f32, icon_dp: f32 },
    SwappedGlyph { box_dp: f32, icon_dp: f32 },
}

/// 头部展开指示控件几何(AccordionControls.kt:92-127 button 48/chevron 24;
/// SettingsCards.kt:102-109 glasmio box 22/icon 17)。
pub fn toggle_affordance(style: CardStyle) -> ToggleAffordance {
    match style {
        CardStyle::Glasmio => ToggleAffordance::SwappedGlyph {
            box_dp: 22.0,
            icon_dp: 17.0,
        },
        CardStyle::Classic | CardStyle::LiquidGlass => ToggleAffordance::RotatingChevron {
            button_dp: 48.0,
            icon_dp: 24.0,
        },
    }
}

/// chevron 目标旋转角度(AccordionChevron, AccordionControls.kt:79-83):
/// 展开 180°, 收起 0°。只对 RotatingChevron 形态有意义。
pub fn chevron_rotation_deg(expanded: bool) -> f32 {
    if expanded {
        180.0
    } else {
        0.0
    }
}

/// 效果动效时长(ms)。LiquidGlass 族(含 glasmio) tween(180)
/// (accordionEffectsSpec, AccordionControls.kt:69-71); classic 走宿主
/// motionScheme 默认档, 未钉死具体数值, 记 None。
pub fn accordion_effects_duration_ms(style: CardStyle) -> Option<u32> {
    if style.is_liquid_glass_family() {
        Some(180)
    } else {
        None
    }
}

/// 空间动效弹簧参数(critically damped)。LiquidGlass 族
/// spring(dampingRatio=1, stiffness=380)(accordionSpatialSpec,
/// AccordionControls.kt:60-66); classic 走宿主默认档, 记 None。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringParams {
    pub damping_ratio: f32,
    pub stiffness: f32,
}

pub fn accordion_spring(style: CardStyle) -> Option<SpringParams> {
    if style.is_liquid_glass_family() {
        Some(SpringParams {
            damping_ratio: 1.0,
            stiffness: 380.0,
        })
    } else {
        None
    }
}

/// 展开/收起状态机(FIX_PLAN B03 验收③)。纯状态, 不含任何 egui 绘制。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ExpandableCardState {
    expanded: bool,
}

impl ExpandableCardState {
    pub const fn new(expanded: bool) -> Self {
        Self { expanded }
    }

    pub const fn expanded(self) -> bool {
        self.expanded
    }

    pub fn toggle(&mut self) -> bool {
        self.expanded = !self.expanded;
        self.expanded
    }

    pub fn set_expanded(&mut self, expanded: bool) {
        self.expanded = expanded;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(liquid_glass: bool, glass_host_present: bool) -> SettingsStyle {
        SettingsStyle::resolve(liquid_glass, glass_host_present)
    }

    #[test]
    fn resolves_three_container_forms() {
        assert_eq!(CardStyle::resolve(style(false, false)), CardStyle::Classic);
        assert_eq!(CardStyle::resolve(style(false, true)), CardStyle::Classic);
        assert_eq!(
            CardStyle::resolve(style(true, false)),
            CardStyle::LiquidGlass
        );
        assert_eq!(CardStyle::resolve(style(true, true)), CardStyle::Glasmio);
    }

    #[test]
    fn corner_radius_per_style() {
        assert_eq!(card_corner_dp(CardStyle::Classic), 16.0);
        assert_eq!(card_corner_dp(CardStyle::LiquidGlass), 26.0);
        assert_eq!(card_corner_dp(CardStyle::Glasmio), 26.0);
    }

    #[test]
    fn content_padding_matches_baseline() {
        let classic = card_content_padding_dp(CardStyle::Classic);
        assert_eq!(classic.left, 16.0);
        assert_eq!(classic.right, 16.0);
        assert_eq!(classic.top, 8.0);
        assert_eq!(classic.bottom, 16.0);
        assert_eq!(card_content_padding_dp(CardStyle::LiquidGlass), classic);
        assert_eq!(
            card_content_padding_dp(CardStyle::Glasmio),
            EdgeInsetsDp::ZERO
        );
    }

    #[test]
    fn header_min_height_differs_for_glasmio() {
        assert_eq!(header_min_height_dp(CardStyle::Classic), 48.0);
        assert_eq!(header_min_height_dp(CardStyle::LiquidGlass), 48.0);
        assert_eq!(header_min_height_dp(CardStyle::Glasmio), 52.0);
    }

    #[test]
    fn header_padding_constants() {
        assert_eq!(header_horizontal_padding_dp(), 16.0);
        assert_eq!(header_vertical_padding_dp(), 8.0);
    }

    #[test]
    fn toggle_affordance_per_style() {
        assert_eq!(
            toggle_affordance(CardStyle::Classic),
            ToggleAffordance::RotatingChevron {
                button_dp: 48.0,
                icon_dp: 24.0
            }
        );
        assert_eq!(
            toggle_affordance(CardStyle::LiquidGlass),
            ToggleAffordance::RotatingChevron {
                button_dp: 48.0,
                icon_dp: 24.0
            }
        );
        assert_eq!(
            toggle_affordance(CardStyle::Glasmio),
            ToggleAffordance::SwappedGlyph {
                box_dp: 22.0,
                icon_dp: 17.0
            }
        );
    }

    #[test]
    fn chevron_rotation_targets() {
        assert_eq!(chevron_rotation_deg(true), 180.0);
        assert_eq!(chevron_rotation_deg(false), 0.0);
    }

    #[test]
    fn motion_specs_only_fixed_for_liquid_glass_family() {
        assert_eq!(accordion_effects_duration_ms(CardStyle::Classic), None);
        assert_eq!(
            accordion_effects_duration_ms(CardStyle::LiquidGlass),
            Some(180)
        );
        assert_eq!(accordion_effects_duration_ms(CardStyle::Glasmio), Some(180));
        assert_eq!(accordion_spring(CardStyle::Classic), None);
        let glass_spring = accordion_spring(CardStyle::LiquidGlass).unwrap();
        assert_eq!(glass_spring.damping_ratio, 1.0);
        assert_eq!(glass_spring.stiffness, 380.0);
        assert_eq!(accordion_spring(CardStyle::Glasmio), Some(glass_spring));
    }

    #[test]
    fn expand_collapse_state_machine() {
        let mut state = ExpandableCardState::new(false);
        assert!(!state.expanded());
        assert!(state.toggle());
        assert!(state.expanded());
        assert!(!state.toggle());
        assert!(!state.expanded());
        state.set_expanded(true);
        assert!(state.expanded());
        state.set_expanded(true);
        assert!(state.expanded());
    }

    #[test]
    fn default_state_is_collapsed() {
        assert!(!ExpandableCardState::default().expanded());
    }
}
