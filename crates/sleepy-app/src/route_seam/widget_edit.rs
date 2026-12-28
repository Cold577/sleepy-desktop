//! WidgetEditScreen.kt:24–107。实例设置随悬浮窗生存，别名偏好由所有实例共享。
use std::collections::{BTreeMap, HashMap};

use chrono::{Datelike, NaiveDate};
use sleepy_app::host::float_runtime::FloatWidgetInstance;
use sleepy_app::render::edit_paint::{show_color_picker, CourseEditAction};
use sleepy_app::render::strings::resolve_string_locale;
use sleepy_app::screens::edit::color_picker::ColorPickerState;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::widgets::edit::{
    add_custom_color_effects, appearance_store, build_edit_sections, build_edit_state,
    remove_custom_color_effects, scroll_confirm, EditReloadInputs, EditState,
    ScrollConfirmDecision, ScrollToggleDecision,
};
use sleepy_app::screens::widgets::ui::{show_edit_page, EditPaintAction};
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_app::widgets::appearance::format_rgb_hex;
use sleepy_app::widgets::cores::{compact_window, edit::display_binding, scroll};
use sleepy_app::widgets::geometry::compact_window_dates;
use sleepy_app::widgets::instance_data::{WidgetFormModels, WidgetWeekSource};
use sleepy_app::widgets::models::DayData;
use sleepy_app::widgets::today_nav::PrefValue;
use sleepy_app::widgets::wide_layout::{wide_settings_remove, wide_settings_write};
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

use crate::{ShellApp, Subpage};

#[derive(Default)]
pub(crate) struct WidgetEdits {
    // 未编辑时沿用创建请求。显式选择默认课表后，None 必须覆盖创建时的绑定。
    bindings: HashMap<i32, Option<i64>>,
    scroll: HashMap<String, bool>,
    compact: HashMap<String, bool>,
    wide: HashMap<String, String>,
    appearance: BTreeMap<String, PrefValue>,
    active: Option<EditState>,
    confirming: bool,
    /// 自定义取色弹窗状态(:391-401 showColorPicker); 离开编辑页或换一个小组件时清掉。
    color_picker: Option<ColorPickerState>,
}

impl WidgetEdits {
    pub(crate) fn binding(&self, instance: &FloatWidgetInstance) -> Option<i64> {
        self.bindings
            .get(&instance.widget_id)
            .copied()
            .unwrap_or(instance.request.binding_table_id)
    }

    pub(crate) fn remove(&mut self, id: i32) {
        self.bindings.remove(&id);
        scroll::delete(&mut self.scroll, id);
        compact_window::delete(&mut self.compact, id);
        wide_settings_remove(&mut self.wide, id);
        appearance_store::remove(&mut self.appearance, id);
        if self
            .active
            .as_ref()
            .is_some_and(|state| state.widget_id == id)
        {
            self.active = None;
            self.confirming = false;
            self.color_picker = None;
        }
    }

    pub(crate) fn cancel_confirmation(&mut self) -> bool {
        std::mem::take(&mut self.confirming)
    }

    pub(crate) fn apply_to_forms(
        &self,
        instance: &FloatWidgetInstance,
        source: &WidgetWeekSource,
        forms: &mut WidgetFormModels,
        today: NaiveDate,
        prefs: &AppPrefs<JsonFilePrefs>,
    ) {
        let id = instance.widget_id;
        let appearance = appearance_store::read(&self.appearance, id);
        forms.today.appearance = Some(appearance.clone());
        forms.two_day.appearance = Some(appearance.clone());
        forms.week.appearance = Some(appearance);
        if !compact_window::applies_to(Some(instance.request.receiver_name)) {
            forms.week.compact_window = forms.week.days.clone();
            return;
        }
        let first = compact_window::resolve(
            compact_window::read(&self.compact, id),
            prefs.is_compact_window_today_first(),
        );
        forms.week.compact_window =
            compact_window_dates(today, first, source.resolved_today(today))
                .into_iter()
                .map(|date| {
                    DayData::new(
                        date,
                        date.weekday().number_from_monday() as i32,
                        source.courses_on(date, false),
                        source.table_for(date).time_json,
                    )
                })
                .collect();
    }
}

pub(crate) fn open(app: &mut ShellApp, id: i32) {
    let Some(instance) = app
        .float_widgets
        .instances()
        .iter()
        .find(|i| i.widget_id == id)
    else {
        return;
    };
    let mut course_counts = HashMap::new();
    for course in app.repo.get_all_courses() {
        *course_counts.entry(course.table_id).or_default() += 1;
    }
    let edits = &mut app.widget_edits;
    edits.confirming = false;
    edits.color_picker = None;
    edits.active = Some(build_edit_state(&EditReloadInputs {
        widget_id: id,
        tables: app
            .repo
            .get_all_tables()
            .into_iter()
            .map(|t| (t.id, t.name))
            .collect(),
        course_counts,
        raw_binding: edits.binding(instance),
        prefs: AppPrefs::new(app.repo.prefs().store().clone()),
        scroll_raw: edits.scroll.clone(),
        compact_raw: edits.compact.clone(),
        wide_raw: edits.wide.clone(),
        appearance_raw: edits.appearance.clone(),
        receiver_class_name: Some(instance.request.receiver_name.to_owned()),
        configure_class_name: None,
    }));
    app.push_subpage(Subpage::WidgetEdit(id));
}

fn dispatch(app: &mut ShellApp, id: i32, action: EditPaintAction) {
    let edits = &mut app.widget_edits;
    let Some(state) = edits.active.as_mut().filter(|state| state.widget_id == id) else {
        return;
    };
    match action {
        EditPaintAction::BindTable(table) => {
            state.current_binding = display_binding(table);
            edits.bindings.insert(id, state.current_binding);
        }
        EditPaintAction::SetAlias(value) => {
            app.repo.prefs_mut().set_widget_use_alias(value);
            state.use_alias = value;
        }
        EditPaintAction::SetCompactTodayFirst(value) => {
            compact_window::write(&mut edits.compact, id, value);
            state.compact_today_first = value;
        }
        EditPaintAction::WideSettings(settings) => {
            // 宽网格方向由接收器决定，实例只存标签侧位。
            state.wide_grid_settings.label_side = settings.label_side;
            wide_settings_write(&mut edits.wide, id, state.wide_grid_settings);
        }
        EditPaintAction::SetAppearance(value) => {
            appearance_store::write(&mut edits.appearance, id, &value);
            state.appearance = appearance_store::read(&edits.appearance, id);
        }
        EditPaintAction::Scroll(ScrollToggleDecision::ShowConfirm) => {
            edits.confirming = true;
            return;
        }
        EditPaintAction::Scroll(ScrollToggleDecision::Write(value)) => {
            scroll::write(&mut edits.scroll, id, value);
            state.scroll_enabled = value;
        }
        EditPaintAction::OpenColorPicker => {
            // 无主题可用的兜底路径(直调 dispatch, 如测试): 取当前底色, 缺省交给
            // ColorPickerState::new 自身的解析失败回落(:63-69 → 0xFF6750A4)。
            // paint() 正常路径在调用本函数前已用 scheme.surface 截获同一动作,
            // 本分支不会在真实绘制帧里触发。
            let initial = state
                .appearance
                .background_color_hex
                .clone()
                .unwrap_or_default();
            edits.color_picker = Some(ColorPickerState::new(&initial));
            return;
        }
        EditPaintAction::RemoveCustomColor(hex) => {
            let Some(effects) = remove_custom_color_effects(state, &hex) else {
                return;
            };
            appearance_store::remove_custom_color(&mut edits.appearance, &hex);
            if effects.appearance_write {
                appearance_store::write(&mut edits.appearance, id, &effects.appearance);
            }
            state.custom_background_colors = effects.custom_colors;
            state.appearance = appearance_store::read(&edits.appearance, id);
        }
    }
    app.pipeline.request_widgets_refresh();
}

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
    id: i32,
) {
    if app.subpages.last() != Some(&Subpage::WidgetEdit(id)) {
        app.widget_edits.color_picker = None;
        return;
    }
    let Some(state) = app
        .widget_edits
        .active
        .as_ref()
        .filter(|s| s.widget_id == id)
    else {
        app.widget_edits.color_picker = None;
        app.close_subpage();
        return;
    };
    let sections = build_edit_sections(state.receiver_simple_name.as_deref());
    let picker_fallback_hex = state.appearance.background_color_hex.clone();
    if let Some(action) = show_edit_page(ui, scheme, settings_style, state, &sections) {
        if matches!(action, EditPaintAction::OpenColorPicker) {
            let initial = picker_fallback_hex.unwrap_or_else(|| {
                let s = scheme.surface;
                let argb = ((s.r() as u32) << 16) | ((s.g() as u32) << 8) | (s.b() as u32);
                format_rgb_hex(argb)
            });
            app.widget_edits.color_picker = Some(ColorPickerState::new(&initial));
        } else {
            dispatch(app, id, action);
        }
        ui.ctx().request_repaint();
    }
    if app.widget_edits.confirming {
        let locale = app.repo.prefs().get_language();
        let label = |key| resolve_string_locale(key, &locale);
        let modal =
            egui::Modal::new(egui::Id::unique(("widget_scroll", id))).show(ui.ctx(), |ui| {
                ui.set_max_width(320.0);
                ui.heading(label("widget_scroll_dialog_title"));
                ui.label(label("widget_scroll_dialog_body"));
                ui.horizontal(|ui| {
                    if ui.button(label("widget_scroll_dialog_cancel")).clicked() {
                        Some(false)
                    } else if ui.button(label("widget_scroll_dialog_confirm")).clicked() {
                        Some(true)
                    } else {
                        None
                    }
                })
                .inner
            });
        if modal.inner.is_some() || modal.should_close() {
            app.widget_edits.cancel_confirmation();
            if let ScrollConfirmDecision::Write(value) = scroll_confirm(modal.inner == Some(true)) {
                dispatch(
                    app,
                    id,
                    EditPaintAction::Scroll(ScrollToggleDecision::Write(value)),
                );
            }
            ui.ctx().request_repaint();
        }
    }
    if let Some(mut picker) = app.widget_edits.color_picker.take() {
        let locale = app.repo.prefs().get_language();
        let title = resolve_string_locale("widget_background_color_custom", &locale);
        let picked = show_color_picker(ui, scheme, &mut picker, &title);
        match picked {
            Some(CourseEditAction::PickerConfirm) => {
                let hex = picker.current_hex();
                if apply_custom_color_pick(app, id, &hex) {
                    app.pipeline.request_widgets_refresh();
                }
                ui.ctx().request_repaint();
            }
            Some(CourseEditAction::PickerCancel) => {
                ui.ctx().request_repaint();
            }
            _ => {
                app.widget_edits.color_picker = Some(picker);
            }
        }
    }
}

/// 取色确认落库(ColorPickerDialog.onConfirm → onAddCustomBackgroundColor):
/// add_custom_color_effects 早退(normalize 失败) → false, 否则列表+外观都写回。
fn apply_custom_color_pick(app: &mut ShellApp, id: i32, hex: &str) -> bool {
    let edits = &mut app.widget_edits;
    let Some(state) = edits.active.as_mut().filter(|s| s.widget_id == id) else {
        return false;
    };
    let Some(effects) = add_custom_color_effects(state, hex) else {
        return false;
    };
    appearance_store::add_custom_color(&mut edits.appearance, hex);
    appearance_store::write(&mut edits.appearance, id, &effects.appearance);
    state.custom_background_colors = effects.custom_colors;
    state.appearance = appearance_store::read(&edits.appearance, id);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::route_seam::widget_management;
    use sleepy_app::screens::widgets::create::build_create_request;
    use sleepy_app::screens::widgets::edit::EditSection;
    use sleepy_app::screens::widgets::management::ManagementAction;
    use sleepy_app::widgets::forms::all_widget_variants;
    use sleepy_app::widgets::geometry::WeekGridWideLabelSide;

    fn fixture(receiver: &str) -> (ShellApp, i32, i32) {
        let mut app = ShellApp::new(AppPrefs::new(JsonFilePrefs::in_memory()), None, None).unwrap();
        app.push_subpage(Subpage::WidgetManagement);
        let variant = all_widget_variants()
            .iter()
            .find(|v| v.receiver_name == receiver)
            .unwrap();
        let request = build_create_request(variant, Some(7)).unwrap();
        let first = app.float_widgets.register(request.clone());
        let second = app.float_widgets.register(request);
        (app, first, second)
    }

    #[test]
    fn management_opens_second_instance_and_returns_to_list() {
        let (mut app, first, second) = fixture("WeekListSmallWidgetReceiver");
        widget_management::dispatch(&mut app, ManagementAction::None);
        widget_management::dispatch(&mut app, ManagementAction::OpenEdit(-1));
        assert_eq!(app.subpages, [Subpage::WidgetManagement]);
        widget_management::dispatch(&mut app, ManagementAction::OpenGallery);
        assert_eq!(app.subpages.last(), Some(&Subpage::WidgetGallery));
        app.close_subpage();
        widget_management::dispatch(&mut app, ManagementAction::OpenEdit(second));
        assert_eq!(app.subpages.last(), Some(&Subpage::WidgetEdit(second)));
        let state = app.widget_edits.active.as_ref().unwrap();
        assert_eq!(state.widget_id, second);
        use EditSection::*;
        assert_eq!(
            build_edit_sections(state.receiver_simple_name.as_deref()),
            [Appearance, Schedule, Alias, Compact, Scroll]
        );
        let mut appearance = state.appearance.clone();
        appearance.opacity = 42;
        let before = app.pipeline.refresh_widgets_requests();
        dispatch(&mut app, first, EditPaintAction::BindTable(Some(9)));
        dispatch(&mut app, second, EditPaintAction::BindTable(None));
        dispatch(
            &mut app,
            second,
            EditPaintAction::SetCompactTodayFirst(false),
        );
        dispatch(&mut app, second, EditPaintAction::SetAppearance(appearance));
        dispatch(&mut app, second, EditPaintAction::SetAlias(true));
        assert_eq!(app.pipeline.refresh_widgets_requests(), before + 4);
        assert!(app.handle_subpage_esc());
        assert_eq!(app.subpages, [Subpage::WidgetManagement]);
        open(&mut app, first);
        let other = app.widget_edits.active.as_ref().unwrap();
        assert_eq!(other.current_binding, Some(7));
        assert!(other.compact_today_first && other.use_alias);
        assert_eq!(other.appearance.opacity, 100);
        app.close_subpage();
        open(&mut app, second);
        let restored = app.widget_edits.active.as_ref().unwrap();
        assert_eq!(restored.current_binding, None);
        assert!(!restored.compact_today_first);
        assert_eq!(restored.appearance.opacity, 42);
        dispatch(&mut app, second, EditPaintAction::BindTable(Some(11)));
        assert_eq!(
            app.widget_edits.binding(&app.float_widgets.instances()[1]),
            Some(11)
        );
    }

    #[test]
    fn escape_dismisses_scroll_confirmation_without_writing() {
        let (mut app, _, id) = fixture("TodayWidgetReceiver");
        open(&mut app, id);
        let before = app.pipeline.refresh_widgets_requests();
        dispatch(
            &mut app,
            id,
            EditPaintAction::Scroll(ScrollToggleDecision::ShowConfirm),
        );
        assert!(app.handle_subpage_esc());
        assert_eq!(app.subpages.last(), Some(&Subpage::WidgetEdit(id)));
        assert_eq!(app.pipeline.refresh_widgets_requests(), before);
        assert_eq!(scroll::read(&app.widget_edits.scroll, id), None);
        for value in [true, false] {
            dispatch(
                &mut app,
                id,
                EditPaintAction::Scroll(ScrollToggleDecision::Write(value)),
            );
            assert_eq!(scroll::read(&app.widget_edits.scroll, id), Some(value));
        }
        app.widget_edits.remove(id);
        assert!(app.widget_edits.active.is_none());
        assert_eq!(scroll::read(&app.widget_edits.scroll, id), None);
    }

    #[test]
    fn wide_grid_restores_side_and_keeps_receiver_direction() {
        let (mut app, _, id) = fixture("WeekGridHorizontalWidgetProvider");
        open(&mut app, id);
        let state = app.widget_edits.active.as_ref().unwrap();
        use EditSection::*;
        assert_eq!(
            build_edit_sections(state.receiver_simple_name.as_deref()),
            [WideGrid, Appearance, Schedule, Alias]
        );
        let mut settings = state.wide_grid_settings;
        settings.label_side = WeekGridWideLabelSide::Right;
        dispatch(&mut app, id, EditPaintAction::WideSettings(settings));
        app.close_subpage();
        open(&mut app, id);
        assert_eq!(
            app.widget_edits.active.as_ref().unwrap().wide_grid_settings,
            settings
        );
        assert_eq!(
            resolve_string_locale(crate::subpage_title(Subpage::WidgetEdit(id)), "en"),
            "Edit Widget"
        );
    }

    /// 确认取色(onAddCustomBackgroundColor): 自定义色列表与外观底色都要写回,
    /// 重开该小组件编辑页后仍能读到。
    #[test]
    fn confirming_custom_color_writes_list_and_appearance() {
        let (mut app, _, id) = fixture("TodayWidgetReceiver");
        open(&mut app, id);
        let before = app.pipeline.refresh_widgets_requests();
        assert!(apply_custom_color_pick(&mut app, id, "#112233"));
        assert_eq!(app.pipeline.refresh_widgets_requests(), before);

        let state = app.widget_edits.active.as_ref().unwrap();
        assert_eq!(
            state.appearance.background_color_hex.as_deref(),
            Some("#112233")
        );
        assert!(state
            .custom_background_colors
            .iter()
            .any(|h| h.eq_ignore_ascii_case("#112233")));

        app.close_subpage();
        open(&mut app, id);
        let restored = app.widget_edits.active.as_ref().unwrap();
        assert_eq!(
            restored.appearance.background_color_hex.as_deref(),
            Some("#112233")
        );
        assert!(restored
            .custom_background_colors
            .iter()
            .any(|h| h.eq_ignore_ascii_case("#112233")));
    }

    /// 移除当前底色命中的自定义色: 底色清空、落库写回, 列表少一项。
    #[test]
    fn removing_current_custom_color_clears_background_and_shrinks_list() {
        let (mut app, _, id) = fixture("TodayWidgetReceiver");
        open(&mut app, id);
        assert!(apply_custom_color_pick(&mut app, id, "#112233"));
        let before_len = app
            .widget_edits
            .active
            .as_ref()
            .unwrap()
            .custom_background_colors
            .len();

        dispatch(
            &mut app,
            id,
            EditPaintAction::RemoveCustomColor("#112233".to_string()),
        );

        let state = app.widget_edits.active.as_ref().unwrap();
        assert_eq!(state.appearance.background_color_hex, None);
        assert_eq!(state.custom_background_colors.len(), before_len - 1);
        assert!(!state
            .custom_background_colors
            .iter()
            .any(|h| h.eq_ignore_ascii_case("#112233")));

        app.close_subpage();
        open(&mut app, id);
        let restored = app.widget_edits.active.as_ref().unwrap();
        assert_eq!(restored.appearance.background_color_hex, None);
        assert!(!restored
            .custom_background_colors
            .iter()
            .any(|h| h.eq_ignore_ascii_case("#112233")));
    }
}
