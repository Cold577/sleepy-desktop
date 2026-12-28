//! widgets-2 本批: 编辑页 Schedule/Alias/Compact 三个分区改用
//! display_mode_option_row(DisplayModeOption 合并口径, SettingsCards.kt:318-368)
//! 后的真实绘制接线锁。整行一个命中矩形: 点文字右侧的空白处(行尾)也能触发与
//! 点文字本身相同的动作; 选中行画出 CHECK_OUTLINED 对勾, 未选中行不画。
//! 纯 CPU 无头 egui Context, 点击前先空画两帧, 让布局与字体图集稳定。

use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::widgets::edit::{build_edit_sections, EditSection, EditState};
use sleepy_app::screens::widgets::ui::{show_edit_page, EditPaintAction};
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::{light_scheme, WakeUpColorScheme};
use sleepy_app::widgets::appearance::TodayWidgetAppearance;
use sleepy_app::widgets::geometry::{
    WeekGridWideLabelSide, WeekGridWideMode, WeekGridWideSettings,
};

fn ctx() -> Context {
    let c = Context::default();
    install_fonts(&c);
    c
}

fn base_input() -> RawInput {
    RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(600.0, 1200.0),
        )),
        ..Default::default()
    }
}

fn style() -> SettingsStyle {
    SettingsStyle::resolve(false, false)
}

/// 同时挂 Schedule/Alias/Compact 三个分区(Compact 要求 receiver 命中
/// compact_window::applies_to 的两个 receiver 之一)。
fn edit_state() -> EditState {
    EditState {
        widget_id: 1,
        current_binding: None,
        available_tables: vec![(7, "数学课表".to_string())],
        use_alias: false,
        receiver_simple_name: Some("WeekListSmallWidgetReceiver".to_string()),
        scroll_enabled: true,
        compact_today_first: true,
        wide_grid_settings: WeekGridWideSettings {
            mode: WeekGridWideMode::Vertical,
            label_side: WeekGridWideLabelSide::Left,
        },
        appearance: TodayWidgetAppearance::default(),
        custom_background_colors: vec![],
    }
}

fn paint(
    c: &Context,
    input: RawInput,
    scheme: &WakeUpColorScheme,
    state: &EditState,
    sections: &[EditSection],
) -> (egui::FullOutput, Option<EditPaintAction>) {
    let mut action = None;
    let mut out = c.run_ui(input, |ui| {
        action = show_edit_page(ui, scheme, style(), state, sections, None);
    });
    out.textures_delta.clear();
    (out, action)
}

fn text_center(output: &egui::FullOutput, needle: &str) -> egui::Pos2 {
    output
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Text(t) if t.galley.text() == needle => {
                Some(egui::pos2(t.pos.x, t.pos.y + t.galley.size().y / 2.0))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("应画出 {needle:?} 行"))
}

fn has_primary_check_near(
    output: &egui::FullOutput,
    scheme: &WakeUpColorScheme,
    row_center_y: f32,
) -> bool {
    output.shapes.iter().any(|c| match &c.shape {
        Shape::Mesh(m) if !m.vertices.is_empty() && m.vertices[0].color == scheme.primary => {
            let b = m.calc_bounds();
            b.center().x > 400.0 && (b.center().y - row_center_y).abs() < 20.0
        }
        _ => false,
    })
}

/// 点行尾空白(文字右侧, 未选中行没有对勾, 该处确为空白)也能触发动作。
#[test]
fn clicking_schedule_option_tail_emits_bind_table() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state();
    let sections = build_edit_sections(state.receiver_simple_name.as_deref());

    for _ in 0..2 {
        let _ = paint(&c, base_input(), &scheme, &state, &sections);
    }
    let (probe, _) = paint(&c, base_input(), &scheme, &state, &sections);
    let center = text_center(&probe, "数学课表");
    let tail = egui::pos2(580.0, center.y);

    let press = RawInput {
        events: vec![
            Event::PointerMoved(tail),
            Event::PointerButton {
                pos: tail,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base_input()
    };
    let _ = paint(&c, press, &scheme, &state, &sections);
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos: tail,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    let (_, action) = paint(&c, release, &scheme, &state, &sections);
    assert_eq!(
        action,
        Some(EditPaintAction::BindTable(Some(7))),
        "点课表选项行尾空白应回传 BindTable(Some(7))"
    );
}

#[test]
fn clicking_alias_option_tail_emits_set_alias() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state();
    let sections = build_edit_sections(state.receiver_simple_name.as_deref());

    for _ in 0..2 {
        let _ = paint(&c, base_input(), &scheme, &state, &sections);
    }
    let (probe, _) = paint(&c, base_input(), &scheme, &state, &sections);
    let center = text_center(&probe, "别名");
    let tail = egui::pos2(580.0, center.y);

    let press = RawInput {
        events: vec![
            Event::PointerMoved(tail),
            Event::PointerButton {
                pos: tail,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base_input()
    };
    let _ = paint(&c, press, &scheme, &state, &sections);
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos: tail,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    let (_, action) = paint(&c, release, &scheme, &state, &sections);
    assert_eq!(
        action,
        Some(EditPaintAction::SetAlias(true)),
        "点别名选项行尾空白应回传 SetAlias(true)"
    );
}

#[test]
fn clicking_compact_option_tail_emits_set_compact_today_first() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state();
    let sections = build_edit_sections(state.receiver_simple_name.as_deref());

    for _ in 0..2 {
        let _ = paint(&c, base_input(), &scheme, &state, &sections);
    }
    let (probe, _) = paint(&c, base_input(), &scheme, &state, &sections);
    let center = text_center(&probe, "今日居于第二位");
    let tail = egui::pos2(580.0, center.y);

    let press = RawInput {
        events: vec![
            Event::PointerMoved(tail),
            Event::PointerButton {
                pos: tail,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base_input()
    };
    let _ = paint(&c, press, &scheme, &state, &sections);
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos: tail,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    let (_, action) = paint(&c, release, &scheme, &state, &sections);
    assert_eq!(
        action,
        Some(EditPaintAction::SetCompactTodayFirst(false)),
        "点三天窗口选项行尾空白应回传 SetCompactTodayFirst(false)"
    );
}

/// 选中行(原名, use_alias=false 时选中)画出 primary 色对勾; 未选中行(别名)不画。
#[test]
fn selected_option_row_paints_check_unselected_does_not() {
    let c = ctx();
    let scheme = light_scheme();
    let state = edit_state();
    let sections = build_edit_sections(state.receiver_simple_name.as_deref());

    for _ in 0..2 {
        let _ = paint(&c, base_input(), &scheme, &state, &sections);
    }
    let (probe, _) = paint(&c, base_input(), &scheme, &state, &sections);
    let selected_y = text_center(&probe, "原名").y;
    let unselected_y = text_center(&probe, "别名").y;

    assert!(
        has_primary_check_near(&probe, &scheme, selected_y),
        "选中的\"原名\"行应画出 primary 色对勾"
    );
    assert!(
        !has_primary_check_near(&probe, &scheme, unselected_y),
        "未选中的\"别名\"行不应画对勾"
    );
}
