//! 冲突叠层第 2 步(接点击/长按)逻辑取形测试: 不经 ShellApp(main.rs 私有
//! 手势状态机), 直接验证 route_seam 装配前就该成立的契约 —
//! 前层卡命中路径与普通单卡一致/后层卡不进 snapshot.cards、两层簇置顶
//! 切换、三层簇轮换周期还原、会话重置恢复默认置顶。

use egui::{Context, RawInput, Rect};
use sleepy_app::render::conflict_paint::{ConflictHitKind, ConflictPaintConfig};
use sleepy_app::render::pages::{show_schedule_page_dated, ScheduleCardStyle, SchedulePageEnv};
use sleepy_app::screens::schedule::conflict::{default_layer_id_order, layout_for_with_session};
use sleepy_app::screens::schedule::ScheduleOverrideSession;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_core::model::Course;

const TJ: &str = sleepy_core::time_table::DEFAULT_TIME_JSON;
const COURSE_ARGB: u32 = 0xFFE57373;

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

fn conflict_cfg(session: ScheduleOverrideSession) -> ConflictPaintConfig {
    ConflictPaintConfig {
        style: "rail".to_string(),
        stack_inset: 7.0,
        rail_inset: 7.0,
        fold_size: 16.0,
        session,
        default_top: std::collections::HashMap::new(),
    }
}

fn paint_and_snapshot(
    courses: &[Course],
    cfg: &ConflictPaintConfig,
) -> sleepy_app::render::pages::ScheduleGridSnapshot {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(900.0, 1400.0),
        )),
        ..Default::default()
    };
    let courses = courses.to_vec();
    let mut snapshot = None;
    let mut output = ctx.run_ui(input, |ui| {
        snapshot = show_schedule_page_dated(
            ui,
            &scheme,
            &courses,
            Some(TJ),
            &[1],
            &SchedulePageEnv::default(),
            &ScheduleCardStyle::default(),
            &[],
            false,
            None,
            Some(cfg),
            |_| COURSE_ARGB,
        );
    });
    output.textures_delta.clear();
    snapshot.expect("第 2 步配置非空时课表页快照必须非空")
}

#[test]
fn front_card_shares_cards_path_back_card_does_not() {
    // 前层卡与普通单卡走同一条 snapshot.cards(既有长按浮起/轻点详情入口);
    // 后层卡不进 snapshot.cards, 只落 conflict_hits 供第 2 步切换判型。
    let courses = vec![course(1, 1, 1, 1), course(2, 1, 1, 1)];
    let cfg = conflict_cfg(ScheduleOverrideSession::default());
    let snapshot = paint_and_snapshot(&courses, &cfg);
    let front = snapshot
        .conflict_hits
        .iter()
        .find(|h| matches!(h.kind, ConflictHitKind::FrontCard))
        .expect("两课冲突簇必有一张顶卡");
    let back = snapshot
        .conflict_hits
        .iter()
        .find(|h| matches!(h.kind, ConflictHitKind::BackCard))
        .expect("两课冲突簇必有一张后层卡");
    assert!(
        snapshot.cards.iter().any(|(c, _)| c.id == front.course_id),
        "顶卡应出现在 snapshot.cards(与普通单卡同路径)"
    );
    assert!(
        !snapshot.cards.iter().any(|(c, _)| c.id == back.course_id),
        "后层卡不应出现在 snapshot.cards(轻点走切换, 不走详情)"
    );
}

#[test]
fn two_layer_cluster_tap_back_switches_top() {
    // 两层簇(layerCount=2<3): 切换走 set_top_override, 不是轮换。
    let courses = vec![course(1, 1, 1, 1), course(2, 1, 1, 1)];
    let key = sleepy_core::conflict::conflict_cluster_key_of(&course(1, 1, 1, 1));
    let defaults = std::collections::HashMap::new();

    let mut session = ScheduleOverrideSession::default();
    let before = layout_for_with_session(&courses, "rail", &session, &defaults, Some(TJ));
    let (_, laid_before) = before.iter().find(|(k, _)| k == &key).expect("有簇");
    let front_before = laid_before
        .iter()
        .find(|l| l.z_rank == 0)
        .expect("必有顶层")
        .course
        .id;

    // 把另一门(非默认顶层)置顶, 模拟轻点后层卡的切换出口。
    let other_id = if front_before == 1 { 2 } else { 1 };
    session.set_top_override(&key, Some(other_id));
    let after = layout_for_with_session(&courses, "rail", &session, &defaults, Some(TJ));
    let (_, laid_after) = after.iter().find(|(k, _)| k == &key).expect("有簇");
    let front_after = laid_after
        .iter()
        .find(|l| l.z_rank == 0)
        .expect("必有顶层")
        .course
        .id;
    assert_eq!(front_after, other_id, "置顶后顶层应换成点击目标");
    assert_ne!(front_after, front_before, "顶层应确实发生了切换");
}

#[test]
fn three_layer_cluster_three_taps_returns_to_original_order() {
    // 三层簇(layerCount=3): 切换走轮换(rotation_steps 加 1); 连点三次
    // (step=3)应回到基准序首位(基线「整周期步数产出值等价基准序」)。
    let courses = vec![course(1, 1, 1, 1), course(2, 1, 1, 1), course(3, 1, 1, 1)];
    let key = sleepy_core::conflict::conflict_cluster_key_of(&course(1, 1, 1, 1));
    let defaults = std::collections::HashMap::new();
    let default_order = default_layer_id_order(&courses);
    assert_eq!(default_order.len(), 3, "三门互冲课应各占一层");

    let mut session = ScheduleOverrideSession::default();
    let front_of = |session: &ScheduleOverrideSession| {
        let laid = layout_for_with_session(&courses, "rail", session, &defaults, Some(TJ));
        let (_, laid) = laid.iter().find(|(k, _)| k == &key).unwrap().clone();
        laid.iter().find(|l| l.z_rank == 0).unwrap().course.id
    };
    let front0 = front_of(&session);
    assert_eq!(front0, default_order[0], "默认序顶层=基准序首位");

    for step in 1..=3 {
        session.on_rotation_step(&key, step);
    }
    let front3 = front_of(&session);
    assert_eq!(front3, front0, "连点三次(三层整周期)应回到原顶层");
}

#[test]
fn session_reset_restores_default_top() {
    // 会话重置(离开课表页 remember 生命周期等价)后, effective_top_override
    // 应退回持久化默认置顶, 不再是重置前的会话态覆盖值。
    let key = "1:1:1".to_string();
    let mut defaults = std::collections::HashMap::new();
    defaults.insert(key.clone(), 7_i64);

    let mut session = ScheduleOverrideSession::default();
    session.set_top_override(&key, Some(9));
    assert_eq!(session.effective_top_override(&key, &defaults), Some(9));

    session.reset();
    assert_eq!(
        session.effective_top_override(&key, &defaults),
        Some(7),
        "重置会话后应恢复持久化默认置顶"
    );
}
