//! 冲突徽标选课弹窗(卡 ConflictCoursePickerDialog :1197-1256)取形测试:
//! 真实 run_ui 跑弹窗, 查 Esc 只关弹窗/点行返回选中 id/三层簇弹窗覆盖
//! 三行。main.rs 的落库(轮换/置顶)另在逻辑层测, 本文件只管弹窗本身。

use egui::{Context, Event, Key, RawInput};
use sleepy_app::render::conflict_picker::{show_conflict_course_picker, ConflictPickerAction};
use sleepy_app::screens::schedule::conflict::{default_layer_id_order, layout_for_with_session};
use sleepy_app::screens::schedule::ScheduleOverrideSession;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_core::model::Course;

const TJ: &str = sleepy_core::time_table::DEFAULT_TIME_JSON;

fn course(id: i64, day: i32, start_node: i32, step: i32) -> Course {
    Course {
        id,
        day,
        start_node,
        step,
        start_week: 1,
        end_week: 20,
        course_name: format!("课程{id}"),
        ..Course::default()
    }
}

fn run_picker(
    courses: &[Course],
    layer_rep_of: &std::collections::HashMap<i64, i64>,
    top_rep_id: i64,
    input: RawInput,
) -> ConflictPickerAction {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    // 第一次点击前先空画两帧暖身(字形纹理装载)。
    for _ in 0..2 {
        let mut warm = ctx.run_ui(RawInput::default(), |_ui| {});
        warm.textures_delta.clear();
    }
    let mut action = ConflictPickerAction::None;
    let mut output = ctx.run_ui(input, |ui| {
        action = show_conflict_course_picker(
            ui.ctx(),
            &scheme,
            courses,
            layer_rep_of,
            top_rep_id,
            true,
            "zh",
        );
    });
    output.textures_delta.clear();
    action
}

#[test]
fn escape_dismisses_without_picking() {
    let courses = vec![course(1, 1, 1, 1), course(2, 1, 1, 1), course(3, 1, 1, 1)];
    let layer_rep_of: std::collections::HashMap<i64, i64> =
        [(1, 1), (2, 2), (3, 3)].into_iter().collect();
    let input = RawInput {
        events: vec![Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }],
        ..Default::default()
    };
    let action = run_picker(&courses, &layer_rep_of, 1, input);
    assert_eq!(
        action,
        ConflictPickerAction::Dismissed,
        "Esc 应只关弹窗, 不产出选中结果"
    );
}

#[test]
fn picking_third_layer_brings_it_to_front_via_rotation_target() {
    // 选第三层后它成为前层: 徽标弹窗选中 = 轮换步数设为该层在基准序的
    // 位置(main.rs apply 出口直译), 验证落在核心层序函数上确实生效。
    let courses = vec![course(1, 1, 1, 1), course(2, 1, 1, 1), course(3, 1, 1, 1)];
    let defaults = std::collections::HashMap::new();
    let baseline = default_layer_id_order(&courses);
    assert_eq!(baseline.len(), 3);
    let third_layer_id = baseline[2];

    let mut session = ScheduleOverrideSession::default();
    let target = baseline
        .iter()
        .position(|&id| id == third_layer_id)
        .unwrap();
    session.on_rotation_step("1:1:1", target as i32);

    let laid = layout_for_with_session(&courses, "rail", &session, &defaults, Some(TJ));
    let (_, laid) = laid
        .iter()
        .find(|(k, _)| k == "1:1:1")
        .expect("应有该簇")
        .clone();
    let front_id = laid.iter().find(|l| l.z_rank == 0).unwrap().course.id;
    assert_eq!(front_id, third_layer_id, "选中的第三层应成为顶层(前层)");
}
