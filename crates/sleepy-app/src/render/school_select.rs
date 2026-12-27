//! C05a: 教务直连选校页渲染 (SchoolSelectScreen.kt 主干子集直译,
//! baseline b356e2349)。范围见 `crate::screens::import::school_select`
//! 模块文档——同城推荐卡与自定义 URL 直连行不在本批移植范围内。

use sleepy_jw::catalog::{
    School, STATUS_GRAD_PENDING, STATUS_GRAD_SUPPORTED, STATUS_LEGACY, STATUS_PENDING,
};

use crate::render::settings::show_settings_list_row;
use crate::render::strings::resolve_string;
use crate::screens::import::school_select::{
    filtered_schools, recent_schools, sections_for, SchoolSelectAction, SchoolSelectState,
};
use crate::screens::mine::settings::layout::SettingsStyle;
use crate::theme::palette::WakeUpColorScheme;

/// `schoolSubtitle` 直译 (SchoolSelectScreen.kt): 协议·网址 + 状态文案,
/// `" · "` 连接, 两段都空则 None。桌面没有 `JwProtocol.displayName`
/// 的直接对位, 复用 sleepy-jw 已移植的 `protocol_display_name`。
fn school_subtitle(school: &School) -> Option<String> {
    let endpoint = if school.url.trim().is_empty() {
        None
    } else {
        let bare = school
            .url
            .replacen("https://", "", 1)
            .replacen("http://", "", 1);
        Some(format!(
            "{} · {}",
            sleepy_jw::draft::protocol_display_name(school.ty.as_deref()),
            bare.trim_end_matches('/')
        ))
    };
    // T13 状态徽章文案复用面: supported/unverified 不渲染(与安卓
    // SchoolStatusBadge 分支一致, 2026-10-18 用户定令 unverified 静默)。
    let status = match school.status.as_str() {
        STATUS_PENDING => Some(resolve_string("jw_pending_pending")),
        STATUS_GRAD_PENDING => Some(format!(
            "{} · {}",
            resolve_string("jw_pending_pending"),
            resolve_string("jw_pending_grad")
        )),
        STATUS_GRAD_SUPPORTED => Some(resolve_string("jw_pending_grad")),
        STATUS_LEGACY => Some(resolve_string("jw_pending_legacy")),
        _ => None,
    };
    let parts: Vec<String> = [endpoint, status].into_iter().flatten().collect();
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" · "))
    }
}

/// `SchoolRow` 直译消费面: 复用既有 `show_settings_list_row`(title/subtitle/
/// enabled), 不可导入的学校(`!canImport`)仍渲染, 只是禁用态变淡——
/// "Every entry can show its availability; the Activity gates actual
/// navigation" 这条安卓注释原样成立: 点击仍发生, 只是不产生选中动作
/// (见 `show_school_select` 对返回值的 `can_import()` 二次判定)。
fn show_school_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    school: &School,
    show_top_separator: bool,
) -> bool {
    let subtitle = school_subtitle(school);
    show_settings_list_row(
        ui,
        scheme,
        style,
        &school.name,
        subtitle.as_deref(),
        None,
        school.can_import(),
        false,
        show_top_separator,
        None,
    )
}

/// `SectionHeader` 直译: 字母分组标题行。像素面(chip 背景/圆角/色值)
/// 留给后续专项批次核对, 本批先保证分组结构与文案正确。
fn show_section_header(ui: &mut egui::Ui, scheme: &WakeUpColorScheme, letter: &str) {
    ui.add_space(8.0);
    ui.colored_label(scheme.primary, letter);
    ui.add_space(2.0);
}

/// 选校页主绘制函数。返回 `Some(SchoolSelectAction)` 当且仅当用户点中
/// 一所 `can_import()` 为真的学校 (对位安卓 "点击仍发生, Activity 层
/// 把关实际导航" 的语义)。
pub fn show_school_select(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    state: &mut SchoolSelectState,
    schools: &[School],
    recent_keys: &[String],
) -> Option<SchoolSelectAction> {
    let mut action = None;

    ui.add(
        egui::TextEdit::singleline(&mut state.query)
            .hint_text(resolve_string("search_school_url"))
            .desired_width(ui.available_width()),
    );
    ui.colored_label(
        scheme.on_surface_variant,
        resolve_string("school_pinyin_hint"),
    );
    ui.add_space(4.0);

    let filtered = filtered_schools(&state.query, schools);
    let supported_count = schools
        .iter()
        .filter(|s| s.is_supported() && s.can_import())
        .count();
    let unverified_count = schools.iter().filter(|s| s.is_unverified()).count();
    ui.horizontal(|ui| {
        ui.colored_label(
            scheme.on_surface_variant,
            resolve_string("jw_catalog_counts")
                .replace("%1$d", &schools.len().to_string())
                .replace("%2$d", &supported_count.to_string())
                .replace("%3$d", &unverified_count.to_string()),
        );
        if !state.query.trim().is_empty() {
            ui.colored_label(
                scheme.primary,
                resolve_string("school_match_count").replace("%1$d", &filtered.len().to_string()),
            );
        }
    });

    if filtered.is_empty() {
        ui.add_space(24.0);
        ui.centered_and_justified(|ui| {
            ui.colored_label(
                scheme.on_surface_variant,
                if schools.is_empty() {
                    resolve_string("loading")
                } else {
                    resolve_string("no_school_found")
                },
            );
        });
        return None;
    }

    // `showRecentSchools = query.isBlank() && recentSchools.isNotEmpty()`。
    if state.query.trim().is_empty() {
        let recent = recent_schools(recent_keys, schools);
        if !recent.is_empty() {
            ui.colored_label(
                scheme.on_surface_variant,
                resolve_string("recent_import_schools"),
            );
            ui.colored_label(
                scheme.on_surface_variant,
                resolve_string("recent_import_schools_hint"),
            );
            for (index, school) in recent.iter().enumerate() {
                if show_school_row(ui, scheme, style, school, index > 0) && school.can_import() {
                    action = Some(SchoolSelectAction::SchoolSelected(school.clone()));
                }
            }
            ui.add_space(8.0);
        }
    }

    for section in sections_for(&filtered) {
        show_section_header(ui, scheme, &section.letter);
        for (index, school) in section.schools.iter().enumerate() {
            if show_school_row(ui, scheme, style, school, index > 0) && school.can_import() {
                action = Some(SchoolSelectAction::SchoolSelected(school.clone()));
            }
        }
    }

    action
}
