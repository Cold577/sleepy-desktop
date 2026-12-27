//! C05a: `Subpage::SchoolSelect` 真实实现, 教务直连选校页接线
//! (B00 占位移交实现, 行为见 `sleepy_app::render::school_select`)。
use crate::ShellApp;
use sleepy_app::render::school_select::show_school_select;
use sleepy_app::screens::import::school_select::{SchoolSelectAction, SchoolSelectState};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    if app.school_select_state.is_none() {
        app.school_select_state = Some(SchoolSelectState::new());
    }
    let recent_keys = app.repo.prefs_mut().get_recent_jw_school_keys();
    let catalog = app.catalog.clone();
    let action = {
        let Some(state) = app.school_select_state.as_mut() else {
            return;
        };
        show_school_select(ui, scheme, settings_style, state, &catalog, &recent_keys)
    };
    // `onSchoolSelected`: RecentJwSchools 记录最近导入(AppPrefs.recordRecentJwSchool
    // 对位) + 进入教务直连既有下一步——桌面没有安卓那样的 WebView 登录页
    // (jw_login 目录本批不许动), 复用既有导入入口页 URL 解析链路
    // (ImportEntryState::ParseText), 与 `self.import_school` 既有消费点
    // (export_diagnostic_dump 回落、start_jw_update 注入)同源。
    if let Some(SchoolSelectAction::SchoolSelected(school)) = action {
        app.repo
            .prefs_mut()
            .record_recent_jw_school(&school.stable_key());
        app.import_text = school.url.clone();
        app.import_school = Some(school);
        app.school_select_state = None;
        app.close_subpage();
    }
}
