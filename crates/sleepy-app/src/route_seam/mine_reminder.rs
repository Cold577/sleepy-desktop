//! 提醒页读写日期规则，打开节假日设置。
use crate::{ShellApp, Subpage};
use sleepy_app::render::settings::show_reminder_page;
use sleepy_app::screens::mine::model::MineRoute;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::mine::settings::reminder::{DateRuleChoices, ReminderGatesSnapshot};
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    let prefs = app.repo.prefs();
    let enabled = prefs.is_holiday_reminder_rules_enabled();
    let before = DateRuleChoices {
        public_holiday: prefs.is_holiday_reminder_public_holiday_enabled(),
        transfer_holiday: prefs.is_holiday_reminder_transfer_holiday_enabled(),
        makeup_workday: prefs.is_holiday_reminder_makeup_workday_enabled(),
        ordinary_weekend: prefs.is_holiday_reminder_ordinary_weekend_enabled(),
    };
    let mut choices = before;
    let mut gates = ReminderGatesSnapshot {
        master_enabled: app.reminder_master,
        before_class_enabled: false,
        fluid_enabled: false,
        daily_enabled: false,
        date_rules_enabled: enabled,
    };
    let clicked = show_reminder_page(ui, scheme, settings_style, &mut gates, false, &mut choices);
    app.reminder_master = gates.master_enabled;
    let prefs = app.repo.prefs_mut();
    if gates.date_rules_enabled != enabled {
        prefs.set_holiday_reminder_rules_enabled(gates.date_rules_enabled);
    }
    if choices.public_holiday != before.public_holiday {
        prefs.set_holiday_reminder_public_holiday_enabled(choices.public_holiday);
    }
    if choices.transfer_holiday != before.transfer_holiday {
        prefs.set_holiday_reminder_transfer_holiday_enabled(choices.transfer_holiday);
    }
    if choices.makeup_workday != before.makeup_workday {
        prefs.set_holiday_reminder_makeup_workday_enabled(choices.makeup_workday);
    }
    if choices.ordinary_weekend != before.ordinary_weekend {
        prefs.set_holiday_reminder_ordinary_weekend_enabled(choices.ordinary_weekend);
    }
    if clicked == Some("reminder_date_rules_advanced_button") {
        app.push_subpage(Subpage::Mine(MineRoute::Holiday));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{install_fonts, AppPrefs, JsonFilePrefs, UiStyle};
    use sleepy_app::render::settings::{SWITCH_TRACK_H_DP, SWITCH_TRACK_W_DP};

    const PANE_W: f32 = 412.0;

    fn reminder_app() -> ShellApp {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(conn, prefs, || 1_700_000_000_000),
            None,
        )
    }

    fn base_input() -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(1280.0, 1400.0),
            )),
            ..Default::default()
        }
    }

    fn new_ctx() -> egui::Context {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        ctx
    }

    fn paint_reminder_page(
        app: &mut ShellApp,
        ctx: &egui::Context,
        scheme: &sleepy_app::theme::palette::WakeUpColorScheme,
        style: sleepy_app::screens::mine::settings::layout::SettingsStyle,
        input: egui::RawInput,
    ) -> egui::FullOutput {
        let pane = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(PANE_W, 1200.0));
        let mut out = ctx.run_ui(input, |ui| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
                ui.set_clip_rect(pane);
                paint(app, ui, scheme, style);
            });
        });
        out.textures_delta.clear();
        out
    }

    fn text_pos(shapes: &[egui::epaint::ClippedShape], text: &str) -> egui::Pos2 {
        shapes
            .iter()
            .find_map(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.job.text == text => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("文案 {text:?} 未上屏"))
    }

    fn switches(shapes: &[egui::epaint::ClippedShape]) -> Vec<egui::Pos2> {
        shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Rect(r)
                    if (r.rect.width() - SWITCH_TRACK_W_DP).abs() < 0.6
                        && (r.rect.height() - SWITCH_TRACK_H_DP).abs() < 0.6 =>
                {
                    Some(r.rect.center())
                }
                _ => None,
            })
            .collect()
    }

    fn click_at(pos: egui::Pos2) -> egui::RawInput {
        egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..base_input()
        }
    }

    // 关: 只有标题/副标题/inactive 文案, 四子开关与 advanced 按钮都不上屏。
    #[test]
    fn date_rules_off_hides_sub_toggles_and_advanced_button() {
        let mut app = reminder_app();
        assert!(!app.repo.prefs().is_holiday_reminder_rules_enabled());
        let ctx = new_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);
        let out = paint_reminder_page(&mut app, &ctx, &scheme, style, base_input());

        let tracks = switches(&out.shapes);
        assert_eq!(tracks.len(), 2, "关闭时只画提醒总开关和日期规则总开关");
        let texts: Vec<String> = out
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        assert!(
            texts.contains(&"当前未生效。关闭时所有日期照常提醒，子选项会保留。".to_owned()),
            "关闭时应显示 inactive 文案"
        );
        for sub in [
            "法定节假日提醒",
            "调休放假日提醒",
            "补班日提醒",
            "普通周末提醒",
            "打开节假日调休设置",
        ] {
            assert!(!texts.contains(&sub.to_owned()), "关闭时不应上屏 {sub}");
        }
        let tonal = out
            .shapes
            .iter()
            .filter(|c| matches!(&c.shape, egui::Shape::Rect(r) if r.fill == scheme.secondary_container))
            .count();
        assert_eq!(tonal, 0, "关闭时不应有 advanced 按钮底色");

        app.repo
            .prefs_mut()
            .set_holiday_reminder_transfer_holiday_enabled(false);
        for enabled in [true, false, true] {
            paint_reminder_page(&mut app, &ctx, &scheme, style, click_at(tracks[1]));
            assert_eq!(
                app.repo.prefs().is_holiday_reminder_rules_enabled(),
                enabled
            );
            assert!(!app
                .repo
                .prefs()
                .is_holiday_reminder_transfer_holiday_enabled());
            let frame = paint_reminder_page(&mut app, &ctx, &scheme, style, base_input());
            assert_eq!(switches(&frame.shapes).len(), if enabled { 6 } else { 2 });
        }
    }

    // 开: 四子开关各自独立写穿, 点击一个不影响其余三个。
    #[test]
    fn date_rules_on_each_sub_toggle_writes_only_itself() {
        let mut app = reminder_app();
        app.repo
            .prefs_mut()
            .set_holiday_reminder_rules_enabled(true);
        let ctx = new_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);

        let read = |app: &ShellApp| {
            let prefs = app.repo.prefs();
            [
                prefs.is_holiday_reminder_public_holiday_enabled(),
                prefs.is_holiday_reminder_transfer_holiday_enabled(),
                prefs.is_holiday_reminder_makeup_workday_enabled(),
                prefs.is_holiday_reminder_ordinary_weekend_enabled(),
            ]
        };
        let mut expected = read(&app);
        for (index, label) in [
            "法定节假日提醒",
            "调休放假日提醒",
            "补班日提醒",
            "普通周末提醒",
        ]
        .into_iter()
        .enumerate()
        {
            let frame = paint_reminder_page(&mut app, &ctx, &scheme, style, base_input());
            let tracks = switches(&frame.shapes);
            assert_eq!(tracks.len(), 6);
            let pos = tracks[index + 2];
            assert!(
                (pos.y - text_pos(&frame.shapes, label).y).abs() < 2.0,
                "开关应与 {label} 同行"
            );
            paint_reminder_page(&mut app, &ctx, &scheme, style, click_at(pos));
            expected[index] = !expected[index];
            assert_eq!(read(&app), expected, "点击 {label} 只能翻转对应设置");
            assert!(app.repo.prefs().is_holiday_reminder_rules_enabled());
        }
    }

    // 点击 advanced 按钮应导航到既有节假日页, 且只有总开关开时按钮才可点。
    #[test]
    fn advanced_button_click_navigates_to_holiday_page() {
        let mut app = reminder_app();
        app.repo
            .prefs_mut()
            .set_holiday_reminder_rules_enabled(true);
        let ctx = new_ctx();
        let scheme = sleepy_app::theme::palette::light_scheme();
        let style = app.settings_style(UiStyle::Classic);

        let first = paint_reminder_page(&mut app, &ctx, &scheme, style, base_input());
        let button_rect = first
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                egui::Shape::Rect(r) if r.fill == scheme.secondary_container => Some(r.rect),
                _ => None,
            })
            .expect("advanced 按钮底色");
        assert!(app.subpages.is_empty(), "点击前未导航");
        let _ = paint_reminder_page(
            &mut app,
            &ctx,
            &scheme,
            style,
            click_at(button_rect.center()),
        );
        assert_eq!(
            vec![Subpage::Mine(MineRoute::Holiday)],
            app.subpages,
            "advanced 按钮应导航到节假日页"
        );
    }
}
