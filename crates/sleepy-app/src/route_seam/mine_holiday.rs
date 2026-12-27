//! parity100 批次 4: `MineRoute::Holiday` 真实页首段——年份翻页卡
//! (G10-058, `HolidaySettingsScreen.kt:264-301`) 与数据源卡
//! (G10-059, `:303-347`、`:524-556`)。此前原样挪用
//! `holiday_rows(true)`（显示设置页灰显三行), 子页标题与内容不符
//! (G10-057 的证据之一)。
//!
//! 调休说明卡/映射卡/日期管理组/维护组(`:352-877`)属同一 `G10-057`
//! 但分属 G10-060 起的后续条目, 本批不实现, 留白不画(不做比安卓多的
//! 行为), 待后续批次按台账顺序补齐。
//!
//! 真实网络拉取(`HolidayManager.getYearEntries`/`refreshYearEntries`)
//! 尚无桌面宿主通道(`host/repo.rs`/`host/prefs_bridge.rs` 均无节假日
//! 覆盖持久化或网络客户端), 故 `DataSourceUiState` 当前只能在
//! 本地瞬时态间切换(刷新点击 → 一帧 Loading → 回落 Loaded), 不接真实
//! 请求; 接入时整段替换本文件内的 `holiday_data_state` 即可, 不涉及
//! `main.rs`。
use chrono::Datelike;

use crate::ShellApp;
use sleepy_app::render::strings::resolve_string_locale;
use sleepy_app::screens::mine::settings::holiday::active_table_name;
use sleepy_app::screens::mine::settings::holiday::{
    data_source_action, data_source_line, year_next_enabled, year_prev_enabled, DataSourceLine,
    DataSourceUiState, MAX_YEAR, MIN_YEAR, SOURCE_ACTION_TOUCH_TARGET_DP,
};
use sleepy_app::screens::mine::settings::layout::{group_corner_dp, SettingsStyle, CARD_GAP_DP};
use sleepy_app::theme::palette::WakeUpColorScheme;

fn year_id(ui: &egui::Ui) -> egui::Id {
    ui.scope_id().with("holiday_settings_year")
}

fn loading_id(ui: &egui::Ui) -> egui::Id {
    ui.scope_id().with("holiday_settings_data_source_loading")
}

/// 卡片外框 (SettingsLayout.groupShape)。
fn card_frame(scheme: &WakeUpColorScheme, settings_style: SettingsStyle) -> egui::Frame {
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(egui::CornerRadius::same(
            group_corner_dp(settings_style) as u8
        ))
}

/// 年份翻页卡 (:264-301): 居中 Row, 两侧翻页按钮按 MIN_YEAR/MAX_YEAR 禁用。
fn paint_year_pager(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
    string: &impl Fn(&str) -> String,
    year: &mut i32,
) {
    card_frame(scheme, settings_style)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.horizontal(|ui| {
                    let prev = ui.add_enabled(
                        year_prev_enabled(*year),
                        egui::Button::new("‹").frame(false),
                    );
                    let prev_clicked = prev.clicked();
                    prev.on_hover_text(string("holiday_year_prev"));
                    if prev_clicked {
                        *year -= 1;
                    }
                    ui.add_space(16.0);
                    ui.label(
                        egui::RichText::new(year.to_string())
                            .strong()
                            .color(scheme.on_surface),
                    );
                    ui.add_space(16.0);
                    let next = ui.add_enabled(
                        year_next_enabled(*year),
                        egui::Button::new("›").frame(false),
                    );
                    let next_clicked = next.clicked();
                    next.on_hover_text(string("holiday_year_next"));
                    if next_clicked {
                        *year += 1;
                    }
                });
            });
        });
    *year = (*year).clamp(MIN_YEAR, MAX_YEAR);
}

/// 数据源卡 (:303-347, :524-556): 标题+标签同行+刷新动作, 失败/空行二选一。
fn paint_data_source_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
    string: &impl Fn(&str) -> String,
    state: DataSourceUiState,
) -> bool {
    let mut refresh_clicked = false;
    card_frame(scheme, settings_style)
        .inner_margin(egui::Margin::symmetric(16, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(string("holiday_data_source"))
                        .strong()
                        .color(scheme.on_surface),
                );
                ui.add_space(10.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(string("holiday_source_label"))
                            .small()
                            .color(scheme.on_surface_variant),
                    )
                    .truncate(),
                );
                let action = data_source_action(matches!(state, DataSourceUiState::Loading));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.set_min_size(egui::vec2(
                        SOURCE_ACTION_TOUCH_TARGET_DP,
                        SOURCE_ACTION_TOUCH_TARGET_DP,
                    ));
                    if action.is_loading {
                        ui.add(egui::Spinner::new().size(20.0));
                    } else {
                        // 刷新字形字面量(无网络键, 非文案表字符): HolidayDataSourceAction
                        // 对应 Icons.Rounded.Refresh, 此处用等宽符号占位绘制。
                        let refresh =
                            ui.add_enabled(action.clickable, egui::Button::new("⟳").frame(false));
                        if refresh.clicked() {
                            refresh_clicked = true;
                        }
                    }
                });
            });
            match data_source_line(state) {
                DataSourceLine::Failed => {
                    ui.add_space(4.0);
                    ui.colored_label(scheme.error, string("holiday_data_failed"));
                    ui.add_space(6.0);
                }
                DataSourceLine::Empty => {
                    ui.add_space(4.0);
                    ui.colored_label(scheme.on_surface_variant, string("holiday_data_empty"));
                    ui.add_space(6.0);
                }
                DataSourceLine::None => {}
            }
        });
    refresh_clicked
}

/// 数据源瞬时态机(无宿主网络通道前的占位): Loading 恒在下一帧回落 Loaded;
/// 点刷新重新进入一帧 Loading(:524-555 行为形态, 非真实请求)。
fn holiday_data_state(ui: &egui::Ui, refresh_requested: bool) -> DataSourceUiState {
    let id = loading_id(ui);
    let mut loading = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(true);
    if refresh_requested {
        loading = true;
    }
    let state = if loading {
        DataSourceUiState::Loading
    } else {
        DataSourceUiState::Loaded
    };
    ui.ctx().data_mut(|d| d.insert_temp(id, false));
    state
}

/// 调休说明卡 (:352-391): 标题 + 副标题(按是否有活跃课表二选一) + 正文 +
/// 课表切换下拉(仅 activeTableId!=null && tables.size>1 时出现, :379)。
fn paint_makeup_info_card(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
    string: &impl Fn(&str) -> String,
) {
    let tables: Vec<(i64, String)> = app
        .pipeline
        .tables()
        .iter()
        .map(|t| (t.id, t.name.clone()))
        .collect();
    let active_table_id = app.pipeline.selected_table_id();
    let show_dropdown = active_table_id.is_some() && tables.len() > 1;
    let subtitle_key = if active_table_id.is_none() {
        "holiday_makeup_no_table"
    } else {
        "holiday_makeup_subtitle"
    };
    let mut select: Option<i64> = None;
    card_frame(scheme, settings_style)
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.label(
                    egui::RichText::new(string("holiday_makeup_title"))
                        .strong()
                        .color(scheme.on_surface),
                );
                ui.colored_label(scheme.on_surface_variant, string(subtitle_key));
                ui.label(
                    egui::RichText::new(string("holiday_mapping_explanation"))
                        .color(scheme.on_surface),
                );
                if show_dropdown {
                    ui.add_space(4.0);
                    let current = active_table_name(&tables, active_table_id);
                    egui::ComboBox::from_id_salt("holiday_table_switch")
                        .selected_text(current.unwrap_or_default())
                        .show_ui(ui, |ui| {
                            for (id, name) in &tables {
                                let chosen = active_table_id == Some(*id);
                                if ui.selectable_label(chosen, name).clicked() {
                                    select = Some(*id);
                                }
                            }
                        });
                }
            });
        });
    if let Some(id) = select {
        let now = app.data_now();
        app.pipeline.select_table(&mut app.repo, id, now);
    }
}

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    let locale = app.repo.prefs().get_language();
    let string = |key: &str| resolve_string_locale(key, &locale);
    let default_year = app.data_now().date().year();
    let year_id = year_id(ui);
    let mut year = ui
        .ctx()
        .data(|d| d.get_temp::<i32>(year_id))
        .unwrap_or(default_year)
        .clamp(MIN_YEAR, MAX_YEAR);

    let mut refresh_clicked = false;
    ui.vertical(|ui| {
        paint_year_pager(ui, scheme, settings_style, &string, &mut year);
        ui.add_space(CARD_GAP_DP);
        let state = holiday_data_state(ui, false);
        refresh_clicked = paint_data_source_card(ui, scheme, settings_style, &string, state);
    });
    if refresh_clicked {
        ui.ctx().data_mut(|d| d.insert_temp(loading_id(ui), true));
    }

    ui.add_space(CARD_GAP_DP);
    paint_makeup_info_card(app, ui, scheme, settings_style, &string);

    ui.ctx().data_mut(|d| d.insert_temp(year_id, year));
}
