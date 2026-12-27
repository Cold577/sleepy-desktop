//! render-1 新增组件: 子页通用外壳样式(SleepySubpageScaffold.kt 全文件)。
//!
//! 基线证据(冻结 b356e2349):
//! - SleepySubpageScaffold.kt:32-35 文档注释: 统一 TopAppBar 颜色、pinned 滚动行为
//!   + nestedScroll 接线、以及跨主题 44/48dp 返回键人体工学;
//! - :62-87 navigationIcon: glasmioChromeEnabled() 为真走
//!   GlasmioIsolatedIconButton(Rounded.ArrowBack), 否则走
//!   GlassIconButton(Outlined.ArrowBack); 本文件口径下 glasmio 分支=44dp 触控靶,
//!   其余(classic / LiquidGlass 非 glasmio)=48dp(GlassIconButton 默认触控靶,
//!   与 AccordionControls.kt:117 GlassIconButton.size(48.dp) 同一控件族);
//! - :95-101 TopAppBarDefaults.topAppBarColors: containerColor=background,
//!   scrolledContainerColor=surfaceContainer, title/nav/action 均 onBackground;
//! - M-130(MASTER_LEDGER.md:159, MAB-15/MBK-02 合并): 现状偏差三点
//!   ①返回键为带底框普通按钮(应为无框 48/44dp 图标按钮)
//!   ②内容滚动区无左右 16 内边距(应补齐, 对齐 SettingsLayout.pageInset)
//!   ③标题文案未走文案表(应走 render::strings::resolve_string)。
//!
//! 本文件只产出 C09b 落地时 paint_subpage 要消费的纯函数(返回键几何/样式、
//! 内容内边距、标题文案解析), 本批(B03)不接入 paint_subpage、不碰 main.rs、
//! 不碰 golden(FIX_PLAN B03: "新增测试: 组件单测; 不碰 golden")。

use crate::render::strings::resolve_string;
use crate::screens::mine::settings::layout::SettingsStyle;

/// 返回键铬样式。Glasmio 走 GlasmioIsolatedIconButton(iOS 44pt 人体工学),
/// 其余走 GlassIconButton(Material 48dp 触控靶)(SleepySubpageScaffold.kt:72-86)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackButtonChrome {
    GlasmioIsolated,
    GlassIconButton,
}

impl BackButtonChrome {
    /// 触控靶最小边长(dp)。文档注释「44/48dp back button ergonomics」
    /// 的两个数值分别对应本枚举两个分支。
    pub const fn touch_target_dp(self) -> f32 {
        match self {
            BackButtonChrome::GlasmioIsolated => 44.0,
            BackButtonChrome::GlassIconButton => 48.0,
        }
    }
}

/// glasmioChromeEnabled() 判据(:72)近似: 复用 SettingsStyle.is_glasmio,
/// 两者同源于 LiquidGlass + glass host 是否存在(SettingsLayout.kt:75-76 与
/// SleepySubpageScaffold 的 glasmio 分支共享同一启用条件口径)。
pub fn resolve_back_button_chrome(style: SettingsStyle) -> BackButtonChrome {
    if style.is_glasmio() {
        BackButtonChrome::GlasmioIsolated
    } else {
        BackButtonChrome::GlassIconButton
    }
}

/// 子页内容区左右内边距(dp)。M-130 现状缺失项, 目标值对齐
/// SettingsLayout.pageInset=16(Theme.kt:412)。
pub const fn content_horizontal_inset_dp() -> f32 {
    16.0
}

/// TopAppBar 配色角色(:95-101)。容器色在滚动前后切换,
/// 标题/返回/操作图标三者统一走 onBackground, 不随滚动变化。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TopAppBarColorRoles {
    pub container: ColorRole,
    pub scrolled_container: ColorRole,
    pub title: ColorRole,
    pub navigation_icon: ColorRole,
    pub action_icon: ColorRole,
}

/// 语义色角色(与具体 WakeUpColorScheme 取色点解耦, 由调用方按角色取值)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorRole {
    Background,
    SurfaceContainer,
    OnBackground,
}

/// 子页 TopAppBar 配色角色表(:95-101), 跨三种容器形态恒定不变
/// (颜色角色不随 classic/LiquidGlass/glasmio 切换, 只有取色结果会变)。
pub const fn top_app_bar_color_roles() -> TopAppBarColorRoles {
    TopAppBarColorRoles {
        container: ColorRole::Background,
        scrolled_container: ColorRole::SurfaceContainer,
        title: ColorRole::OnBackground,
        navigation_icon: ColorRole::OnBackground,
        action_icon: ColorRole::OnBackground,
    }
}

/// 标题文案单点: 走 render::strings::resolve_string, 不接受调用方传入裸文案
/// (M-130 现状③的修复点)。key 未知时 resolve_string 原样回落, 调用方不必
/// 额外兜底。
pub fn subpage_title(key: &str) -> String {
    single_line(&resolve_string(key))
}

/// maxLines=1 + TextOverflow.Ellipsis 的前置决策(:65-69): 多行文案先折叠到
/// 第一行, 真正的省略号绘制仍由 painter 按测得宽度处理, 本函数只锁"取第一行"
/// 这一步决策, 不做像素级省略号。
fn single_line(text: &str) -> String {
    text.lines().next().unwrap_or("").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(liquid_glass: bool, glass_host_present: bool) -> SettingsStyle {
        SettingsStyle::resolve(liquid_glass, glass_host_present)
    }

    #[test]
    fn back_button_chrome_resolution() {
        assert_eq!(
            resolve_back_button_chrome(style(false, false)),
            BackButtonChrome::GlassIconButton
        );
        assert_eq!(
            resolve_back_button_chrome(style(false, true)),
            BackButtonChrome::GlassIconButton
        );
        assert_eq!(
            resolve_back_button_chrome(style(true, false)),
            BackButtonChrome::GlassIconButton
        );
        assert_eq!(
            resolve_back_button_chrome(style(true, true)),
            BackButtonChrome::GlasmioIsolated
        );
    }

    #[test]
    fn touch_targets_are_44_and_48() {
        assert_eq!(BackButtonChrome::GlasmioIsolated.touch_target_dp(), 44.0);
        assert_eq!(BackButtonChrome::GlassIconButton.touch_target_dp(), 48.0);
    }

    #[test]
    fn content_inset_is_16dp() {
        assert_eq!(content_horizontal_inset_dp(), 16.0);
    }

    #[test]
    fn color_roles_are_fixed() {
        let roles = top_app_bar_color_roles();
        assert_eq!(roles.container, ColorRole::Background);
        assert_eq!(roles.scrolled_container, ColorRole::SurfaceContainer);
        assert_eq!(roles.title, ColorRole::OnBackground);
        assert_eq!(roles.navigation_icon, ColorRole::OnBackground);
        assert_eq!(roles.action_icon, ColorRole::OnBackground);
    }

    #[test]
    fn title_resolves_through_string_table() {
        // 未知键原样回落(resolve_string 单点口径), 不应 panic 也不应吞键。
        let resolved = subpage_title("__not_a_real_key__");
        assert_eq!(resolved, "__not_a_real_key__");
    }

    #[test]
    fn title_collapses_to_first_line() {
        assert_eq!(single_line("第一行\n第二行"), "第一行");
        assert_eq!(single_line("独立一行"), "独立一行");
        assert_eq!(single_line(""), "");
    }
}
