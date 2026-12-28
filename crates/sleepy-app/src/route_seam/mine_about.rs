//! B00 路由接缝预埋: `MineRoute::About` 分支绘制体原样搬迁, 行为零变化。
//! 后续 C06a 落地时只改本文件, 不再触碰 main.rs。
use crate::ShellApp;
use sleepy_app::render::settings::{show_about_page, AboutUpdateUi};
use sleepy_app::render::strings::resolve_string;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    // P2-4: 版本详情消费基线 about_version_detail 双槽模板,
    // 版本真源 = about.rs VERSION_NAME/VERSION_CODE(基线 v1.1.0/10100)。
    let version = resolve_string("about_version_detail")
        .replacen("%1$s", sleepy_app::screens::mine::about::VERSION_NAME, 1)
        .replacen(
            "%2$d",
            &sleepy_app::screens::mine::about::VERSION_CODE.to_string(),
            1,
        );
    // P2-3: 更新 banner(dismiss 按版本持久化) + 自动检查开关
    // (关闭 → clearCache), 基线 AboutScreen.kt:312/:434 生产接线。
    let mut update_ui = AboutUpdateUi {
        update_version: app
            .update_notice
            .update_available()
            .filter(|_| app.update_notice.visible())
            .map(|u| u.version.clone()),
        update_check_enabled: app.repo.prefs().is_update_check_enabled(),
    };
    let about_action = show_about_page(ui, scheme, settings_style, &version, &mut update_ui);
    app.handle_about_page_action(about_action);
}

/// C06a: 关于页点击出口的用系统打开链接分派——仅决策"点哪打开哪",
/// 真实调用交给 `app.external_opener`(生产 `open_external`, 测试记录闭包)。
/// 基线:
/// - `OpenUpdatePage`: AboutScreen.kt:307-311 浏览器开
///   `https://github.com/lingion/sleepy/releases/tag/v{version}`,
///   版本取 `update_notice.update_available()`(镜像站只代理下载, 浏览器入口
///   一律走主站)。
/// - `Card("about_author_link")`: :589 作者卡固定字面量
///   `ABOUT_AUTHOR_GITHUB_URL`。
/// - `Card("about_source"|"about_privacy"|"about_license_title")`:
///   :670-712 三外链, 目标取 `about_external_links` 同名 key 的
///   `destination`(当前 `about_page_cards` 锁定的分组键是单一
///   `about_external_links`, 渲染侧尚未把三条外链拆成独立可点行——
///   本函数只负责按 key 找目标, 哪些 key 真正会被触发由渲染侧结构决定)。
/// 其余 `Card(_)` 不是外链点击, 不在本函数处理。
pub(crate) fn open_action_target(
    app: &ShellApp,
    action: &sleepy_app::render::settings::AboutPageAction,
) -> Option<std::borrow::Cow<'static, str>> {
    use sleepy_app::render::settings::AboutPageAction;
    use sleepy_app::screens::mine::about::{about_external_links, ABOUT_AUTHOR_GITHUB_URL};
    match action {
        AboutPageAction::OpenUpdatePage => {
            let version = app.update_notice.update_available()?.version.clone();
            Some(std::borrow::Cow::Owned(format!(
                "https://github.com/lingion/sleepy/releases/tag/v{version}"
            )))
        }
        AboutPageAction::Card("about_author_link") => {
            Some(std::borrow::Cow::Borrowed(ABOUT_AUTHOR_GITHUB_URL))
        }
        AboutPageAction::Card(key) => about_external_links(false)
            .into_iter()
            .find(|link| link.key == *key)
            .map(|link| std::borrow::Cow::Borrowed(link.destination)),
        _ => None,
    }
}

/// 真正执行打开: 取目标串后交给 `app.external_opener`; 失败只落决策层静默
/// (平台面归 CI/用户机, 与 `OpenUpdatePage` 注释"真实浏览器唤起平台面归 CI"
/// 同口径, 本层不弹 UI 提示)。
pub(crate) fn dispatch(app: &mut ShellApp, action: &sleepy_app::render::settings::AboutPageAction) {
    if let Some(target) = open_action_target(app, action) {
        let _ = (app.external_opener)(target.as_ref());
    }
}
