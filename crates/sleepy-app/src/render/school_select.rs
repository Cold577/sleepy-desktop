//! C05a: 教务直连选校页渲染 (SchoolSelectScreen.kt 主干子集直译,
//! baseline b356e2349)。范围见 `crate::screens::import::school_select`
//! 模块文档——同城推荐卡与自定义 URL 直连行不在本批移植范围内。
//!
//! school-select-look 批: 补齐搜索框/计数行/分组标题/字母索引栏的像素面
//! (:230-300 索引栏显示条件与换算、:350-400 搜索框与计数行、:430-540 列表
//! 与索引栏横排、:1010-1090 SectionHeader/AlphabetIndexBar)。本批固定范围:
//! 不碰同城推荐卡、自定义教务网址入口与学校行外观——这三块仍留给后续批次。

use egui::{FontId, Margin, Rect, Sense, Vec2};

use sleepy_jw::catalog::{
    School, STATUS_GRAD_PENDING, STATUS_GRAD_SUPPORTED, STATUS_LEGACY, STATUS_PENDING,
};

use crate::render::filled_text_field::{filled_text_field, FilledTextFieldOptions};
use crate::render::settings::show_settings_list_row;
use crate::render::strings::resolve_string;
use crate::render::theme::with_alpha;
use crate::screens::import::school_select::{
    current_letter_for_offset, filtered_schools, letter_index_from_ratio, recent_schools,
    sections_for, SchoolSelectAction, SchoolSelectState,
};
use crate::screens::mine::settings::layout::SettingsStyle;
use crate::theme::fonts::bold_family;
use crate::theme::mode::alpha;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{font_size, text_format, TypeToken};

/// 右侧字母索引栏总宽(dp), 含栏自身右内边距 4——对位安卓
/// `AlphabetIndexBar` 的 `Modifier.width(32.dp)`。
const INDEX_BAR_WIDTH: f32 = 32.0;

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

/// `SectionHeader` 直译(:1010-1028): 外边距上下 8、左右 4; 字母用
/// titleSmall 加粗(`bold_family`)、primary, 背后 `primaryContainer`
/// 乘发丝透明度(`alpha::HAIRLINE`)的小底块, 圆角 extraSmall, 内边距左右
/// 10 上下 2。返回本行在列表内容坐标系里的顶部 y(含上边距), 供调用方记录
/// `section_offsets`(对位安卓 `letterToIndex` 的像素版)。
fn show_section_header(ui: &mut egui::Ui, scheme: &WakeUpColorScheme, letter: &str) -> f32 {
    const OUTER_MARGIN_V: f32 = 8.0;
    const OUTER_MARGIN_H: f32 = 4.0;
    const CHIP_PAD_H: f32 = 10.0;
    const CHIP_PAD_V: f32 = 2.0;

    let header_top = ui.cursor().top();

    let font_id = FontId::new(font_size(TypeToken::TitleSmall), bold_family());
    let galley = ui
        .painter()
        .layout_no_wrap(letter.to_string(), font_id, scheme.primary);
    let chip_size = galley.size() + Vec2::new(CHIP_PAD_H * 2.0, CHIP_PAD_V * 2.0);
    let row_height = chip_size.y + OUTER_MARGIN_V * 2.0;

    let (outer_rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), row_height), Sense::hover());

    let chip_rect = Rect::from_min_size(
        outer_rect.min + Vec2::new(OUTER_MARGIN_H, OUTER_MARGIN_V),
        chip_size,
    );
    let painter = ui.painter();
    painter.rect_filled(
        chip_rect,
        corner_radius(ShapeToken::ExtraSmall),
        with_alpha(scheme.primary_container, alpha::HAIRLINE),
    );
    painter.galley(
        chip_rect.min + Vec2::new(CHIP_PAD_H, CHIP_PAD_V),
        galley,
        scheme.primary,
    );

    header_top
}

/// `AlphabetIndexBar` 直译(:1030-1086): 按下/拖动换算字母下标
/// (`letter_index_from_ratio` 纯函数)、瞬间跳转(写 `pending_scroll_to`,
/// 下一帧被列表的 `ScrollArea` 消费,不传 `f32::MAX`); 当前字母加粗
/// primary + `primaryContainer` 乘非激活透明度(`alpha::INACTIVE`)的底块,
/// 其余字母 onSurfaceVariant、无底。每个字母占等高一格、水平居中
/// (对位 `Arrangement.SpaceEvenly` + `CenterHorizontally`), 右内边距 4。
fn show_alphabet_index_bar(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    letters: &[String],
    active_letter: Option<&str>,
    section_offsets: &[(String, f32)],
    pending_scroll_to: &mut Option<f32>,
) {
    const RIGHT_PADDING: f32 = 4.0;
    const CHIP_PAD_H: f32 = 4.0;
    const CHIP_PAD_V: f32 = 1.0;

    let bar_rect = ui.available_rect_before_wrap();
    let response = ui.allocate_rect(bar_rect, Sense::click_and_drag());

    if response.is_pointer_button_down_on() {
        if let Some(pos) = response.interact_pointer_pos() {
            let y = pos.y - bar_rect.top();
            if let Some(idx) = letter_index_from_ratio(y, bar_rect.height(), letters.len()) {
                if let Some(letter) = letters.get(idx) {
                    if let Some(offset) = section_offsets
                        .iter()
                        .find(|(l, _)| l == letter)
                        .map(|(_, o)| *o)
                    {
                        *pending_scroll_to = Some(offset);
                    }
                }
            }
        }
    }

    if letters.is_empty() {
        return;
    }

    let slot_height = bar_rect.height() / letters.len() as f32;
    let content_center_x = bar_rect.left() + (bar_rect.width() - RIGHT_PADDING) / 2.0;
    let painter = ui.painter();
    for (index, letter) in letters.iter().enumerate() {
        let is_active = active_letter == Some(letter.as_str());
        let slot_center_y = bar_rect.top() + slot_height * (index as f32 + 0.5);
        let (font_id, color) = if is_active {
            (
                FontId::new(font_size(TypeToken::LabelSmall), bold_family()),
                scheme.primary,
            )
        } else {
            (
                text_format(TypeToken::LabelSmall).font_id,
                scheme.on_surface_variant,
            )
        };
        let galley = painter.layout_no_wrap(letter.clone(), font_id, color);
        let chip_size = galley.size() + Vec2::new(CHIP_PAD_H * 2.0, CHIP_PAD_V * 2.0);
        let chip_rect =
            Rect::from_center_size(egui::pos2(content_center_x, slot_center_y), chip_size);
        if is_active {
            painter.rect_filled(
                chip_rect,
                corner_radius(ShapeToken::ExtraSmall),
                with_alpha(scheme.primary_container, alpha::INACTIVE),
            );
        }
        painter.galley(
            chip_rect.min + Vec2::new(CHIP_PAD_H, CHIP_PAD_V),
            galley,
            color,
        );
    }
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

    // 搜索框(:374-391 非 Glasmio 分支): 占位 search_school_url、
    // supportingText school_pinyin_hint, 左右 16、上下 8; 原来单独画的那行
    // 提示文字已删除, 并入 `filled_text_field` 的 supporting_text。
    egui::Frame::new()
        .inner_margin(Margin::symmetric(16, 8))
        .show(ui, |ui| {
            filled_text_field(
                ui,
                scheme,
                &mut state.query,
                FilledTextFieldOptions {
                    hint: Some(&resolve_string("search_school_url")),
                    supporting_text: Some(&resolve_string("school_pinyin_hint")),
                    id_salt: Some("school_select_search"),
                    ..Default::default()
                },
            );
        });

    let filtered = filtered_schools(&state.query, schools);
    let supported_count = schools
        .iter()
        .filter(|s| s.is_supported() && s.can_import())
        .count();
    let unverified_count = schools.iter().filter(|s| s.is_unverified()).count();
    let query_blank = state.query.trim().is_empty();

    // 计数行(:395-409): 左右 20、上下 4, 两端对齐——左总数 bodySmall
    // onSurfaceVariant, 右匹配数 bodySmall primary(仅搜索时显示)。
    egui::Frame::new()
        .inner_margin(Margin::symmetric(20, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(egui::text::LayoutJob::single_section(
                    resolve_string("jw_catalog_counts")
                        .replace("%1$d", &schools.len().to_string())
                        .replace("%2$d", &supported_count.to_string())
                        .replace("%3$d", &unverified_count.to_string()),
                    {
                        let mut format = text_format(TypeToken::BodySmall);
                        format.color = scheme.on_surface_variant;
                        format
                    },
                )));
                if !query_blank {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(egui::text::LayoutJob::single_section(
                            resolve_string("school_match_count")
                                .replace("%1$d", &filtered.len().to_string()),
                            {
                                let mut format = text_format(TypeToken::BodySmall);
                                format.color = scheme.primary;
                                format
                            },
                        )));
                    });
                }
            });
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
        state.section_offsets.clear();
        return None;
    }

    let sections = sections_for(&filtered);
    // `showIndexBar = query.isBlank() && sections.size > 1`(:260)。
    let show_index_bar = query_blank && sections.len() > 1;

    // 列表单独一个竖向滚动区, 占满剩余高度; 外层子页壳(main.rs
    // paint_subpage)对 `Subpage::SchoolSelect` 已不再套整页滚动(school-
    // select-look 批改动), 这里的 `ui.available_height()`/`available_width()`
    // 因此是真实剩余空间, 不是未裁剪的内容高度。
    let available_height = ui.available_height();
    let total_width = ui.available_width();
    let list_width = if show_index_bar {
        (total_width - INDEX_BAR_WIDTH).max(0.0)
    } else {
        total_width
    };

    // 取走上一帧索引栏按下/拖动写入的跳转目标, 本帧只消费一次——避免每帧
    // 都把偏移锁死导致用户之后的手动滚动被弹回(对位安卓一次性
    // `scope.launch { listState.scrollToItem(idx) }`)。
    let pending_scroll = state.pending_scroll_to.take();
    let mut new_offsets: Vec<(String, f32)> = Vec::with_capacity(sections.len());
    let mut current_scroll_offset = 0.0f32;

    // 外层只负责把列表区与索引栏区左右并排、顶端对齐(默认按行高纵向居中,
    // 这里改成 Align::Min 让两者都从计数行下方顶端开始)。
    ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
        ui.spacing_mut().item_spacing.x = 0.0;

        // allocate_ui 沿用父级(此刻是左到右)的布局方向, 子区域里的 ScrollArea
        // 内容又沿用它, 分组标题与学校行因此横着排而不是竖排。这里显式给
        // 子区域竖排布局, 并 set_width 让 ScrollArea 按列表宽度(而非父级
        // 剩余宽度)折行。
        ui.allocate_ui_with_layout(
            Vec2::new(list_width, available_height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(list_width);
                let mut scroll_area = egui::ScrollArea::vertical()
                    .id_salt("school_select_list")
                    .auto_shrink([false, false]);
                if let Some(offset) = pending_scroll {
                    scroll_area = scroll_area.vertical_scroll_offset(offset);
                }
                let output = scroll_area.show(ui, |ui| {
                    // 列表内容坐标系原点: 本帧第一个控件绘制前的光标位置。分组
                    // 标题的偏移都相对这一点记录, 与滚动区自身的滚动量无关
                    // (ScrollArea 内容布局坐标恒定, 不随滚动偏移重算)。
                    let content_top = ui.cursor().top();

                    // `showRecentSchools = query.isBlank() && recentSchools.isNotEmpty()`。
                    if query_blank {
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
                                if show_school_row(ui, scheme, style, school, index > 0)
                                    && school.can_import()
                                {
                                    action =
                                        Some(SchoolSelectAction::SchoolSelected(school.clone()));
                                }
                            }
                            ui.add_space(8.0);
                        }
                    }

                    for section in &sections {
                        let header_top = show_section_header(ui, scheme, &section.letter);
                        new_offsets.push((section.letter.clone(), header_top - content_top));
                        for (index, school) in section.schools.iter().enumerate() {
                            if show_school_row(ui, scheme, style, school, index > 0)
                                && school.can_import()
                            {
                                action = Some(SchoolSelectAction::SchoolSelected(school.clone()));
                            }
                        }
                    }
                });
                current_scroll_offset = output.state.clamped_offset().y;
            },
        );

        if show_index_bar {
            ui.allocate_ui_with_layout(
                Vec2::new(INDEX_BAR_WIDTH, available_height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    let letters: Vec<String> = sections
                        .iter()
                        .map(|section| section.letter.clone())
                        .collect();
                    // activeLetter(:299-310) 的连续坐标版: 列表顶部落在哪一组
                    // 的区间里就高亮哪个字母, 顶部仍在最近学校卡片区时没有
                    // 当前字母(对位 :299 firstVisible 落在 sectionStartIndex
                    // 之前)。
                    let active_letter =
                        current_letter_for_offset(&new_offsets, current_scroll_offset);
                    show_alphabet_index_bar(
                        ui,
                        scheme,
                        &letters,
                        active_letter.as_deref(),
                        &new_offsets,
                        &mut state.pending_scroll_to,
                    );
                },
            );
        }
    });

    state.section_offsets = new_offsets;

    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::mine::settings::layout::SettingsStyle;
    use crate::theme::palette::light_scheme;
    use sleepy_jw::catalog::School;

    fn scheme() -> WakeUpColorScheme {
        light_scheme()
    }

    fn school(sort_key: &str, name: &str, url: &str) -> School {
        let mut s = School::new(sort_key, name, url, Some("shuwei_m"));
        s.sort_key_full = sort_key.to_string();
        s.catalog_id = name.to_string();
        s
    }

    /// 五所学校各占一个首字母(A..E), 保证 `sections.len() > 1`、索引栏
    /// 有足够的字母用来区分"顶部"与"底部"命中不同分组。
    fn five_section_schools() -> Vec<School> {
        [
            ("aacaa", "A1大学"),
            ("bbcbb", "B1大学"),
            ("cccbc", "C1大学"),
            ("ddcdd", "D1大学"),
            ("eecee", "E1大学"),
        ]
        .into_iter()
        .map(|(k, n)| school(k, n, "https://x.example"))
        .collect()
    }

    /// 跑一帧并丢弃纹理增量, 对位 `filled_text_field` 测试里的 `run_once`。
    fn run_frame(
        ctx: &egui::Context,
        width: f32,
        height: f32,
        events: Vec<egui::Event>,
        mut body: impl FnMut(&mut egui::Ui),
    ) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                Vec2::new(width, height),
            )),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| body(ui));
        output.textures_delta.clear();
    }

    fn press_at(pos: egui::Pos2) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::default(),
        }
    }

    #[test]
    fn index_bar_shown_when_query_blank_and_hidden_while_searching() {
        let s = scheme();
        let style = SettingsStyle::resolve(false, false);
        let schools = five_section_schools();
        let ctx = egui::Context::default();
        let mut state = SchoolSelectState::new();

        // 点击前先空画两帧, 让滚动区/字体布局状态稳定。
        for _ in 0..2 {
            run_frame(&ctx, 480.0, 600.0, vec![], |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            });
        }
        assert_eq!(state.section_offsets.len(), 5, "五所学校各占一组");

        // 索引栏宽 32、右内边距 4, 点击列表区最右侧贴底部位置, 命中最后
        // 一组(ratio 钳到 0.999)。
        let click = egui::pos2(480.0 - 16.0, 599.0);
        run_frame(&ctx, 480.0, 600.0, vec![press_at(click)], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[]);
        });
        let last_offset = state.section_offsets.last().unwrap().1;
        assert_eq!(
            state.pending_scroll_to,
            Some(last_offset),
            "搜索为空且分组数大于一时应显示索引栏, 按住底部应命中最后一组"
        );

        // 切到非空搜索词: 索引栏不再显示, 同一位置的按压不应再产生跳转。
        state.pending_scroll_to = None;
        state.query = "A1".to_string();
        run_frame(&ctx, 480.0, 600.0, vec![], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[]);
        });
        run_frame(&ctx, 480.0, 600.0, vec![press_at(click)], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[]);
        });
        assert_eq!(
            state.pending_scroll_to, None,
            "输入搜索词后不应再显示索引栏, 同一位置按压不应产生跳转"
        );
    }

    #[test]
    fn dragging_index_bar_follows_pointer_to_different_letters() {
        let s = scheme();
        let style = SettingsStyle::resolve(false, false);
        let schools = five_section_schools();
        let ctx = egui::Context::default();
        let mut state = SchoolSelectState::new();

        // 用较高的画布让顶部固定控件(搜索框/计数行)的高度相对索引栏总高
        // 可忽略不计, 避免像素级断言依赖那两块的精确高度。点击前先空画
        // 两帧。
        const WIDTH: f32 = 480.0;
        const HEIGHT: f32 = 2000.0;
        for _ in 0..2 {
            run_frame(&ctx, WIDTH, HEIGHT, vec![], |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            });
        }

        let bar_x = WIDTH - 16.0;

        // 按住栏中部: 落在中间某个分组, 不是最后一组。
        run_frame(
            &ctx,
            WIDTH,
            HEIGHT,
            vec![press_at(egui::pos2(bar_x, HEIGHT / 2.0))],
            |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            },
        );
        let mid_target = state.pending_scroll_to;
        let last_offset = state.section_offsets.last().unwrap().1;
        assert!(mid_target.is_some(), "栏中部的按压应命中某个分组");
        assert_ne!(mid_target, Some(last_offset), "栏中部不应命中最后一组");

        // 拖动(用 PointerMoved + 按住)到栏底部: 命中最后一组, 与中部不同。
        state.pending_scroll_to = None;
        run_frame(
            &ctx,
            WIDTH,
            HEIGHT,
            vec![
                egui::Event::PointerMoved(egui::pos2(bar_x, HEIGHT - 1.0)),
                press_at(egui::pos2(bar_x, HEIGHT - 1.0)),
            ],
            |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            },
        );
        let bottom_target = state.pending_scroll_to;
        assert_eq!(bottom_target, Some(last_offset), "拖到栏底部应命中最后一组");
        assert_ne!(mid_target, bottom_target, "拖动时跟着指针换到不同分组");
    }
    /// 捕获一帧的完整输出(含绘制形状), 供按文字内容断言竖排位置用。
    fn run_frame_capture(
        ctx: &egui::Context,
        width: f32,
        height: f32,
        events: Vec<egui::Event>,
        mut body: impl FnMut(&mut egui::Ui),
    ) -> egui::FullOutput {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                Vec2::new(width, height),
            )),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| body(ui));
        output.textures_delta.clear();
        output
    }

    /// 在(可能嵌套的) `Shape::Vec` 里找第一个文字内容与 `text` 完全相等的
    /// `Shape::Text`, 返回其 `pos`(galley 原点, 通常是首字符左上角)。
    fn find_text_pos(shapes: &[egui::epaint::ClippedShape], text: &str) -> Option<egui::Pos2> {
        fn walk(shape: &egui::Shape, text: &str) -> Option<egui::Pos2> {
            match shape {
                egui::Shape::Text(ts) => (ts.galley.text() == text).then_some(ts.pos),
                egui::Shape::Vec(nested) => nested.iter().find_map(|s| walk(s, text)),
                _ => None,
            }
        }
        shapes.iter().find_map(|cs| walk(&cs.shape, text))
    }

    /// 二十二所学校各占一个首字母(A..V), 分组数大于二十, 用于校验超出
    /// 视口时索引栏仍能把最后一组滚进可见区域。
    fn many_section_schools() -> Vec<School> {
        ('a'..='v')
            .enumerate()
            .map(|(i, c)| {
                let key = format!("{c}{c}");
                let name = format!("{}{}大学", c.to_ascii_uppercase(), i);
                school(&key, &name, "https://x.example")
            })
            .collect()
    }

    #[test]
    fn section_offsets_increase_by_at_least_one_header_and_row() {
        let s = scheme();
        let style = SettingsStyle::resolve(false, false);
        let schools = five_section_schools();
        let ctx = egui::Context::default();
        let mut state = SchoolSelectState::new();

        // 点击前先空画两帧, 让滚动区/字体布局状态稳定。
        for _ in 0..2 {
            run_frame(&ctx, 480.0, 600.0, vec![], |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            });
        }

        assert_eq!(state.section_offsets.len(), 5, "五所学校各占一组");
        for pair in state.section_offsets.windows(2) {
            let prev = pair[0].1;
            let next = pair[1].1;
            assert!(
                next > prev,
                "分组标题应竖排递增, 不应横排导致偏移持平或变小: {prev} -> {next}"
            );
            assert!(
                next - prev >= 60.0,
                "相邻分组标题的偏移差应至少 60(一个标题加一行学校): {prev} -> {next}"
            );
        }
    }

    #[test]
    fn schools_in_different_sections_are_stacked_vertically_not_side_by_side() {
        let s = scheme();
        let style = SettingsStyle::resolve(false, false);
        let schools = five_section_schools();
        let ctx = egui::Context::default();
        let mut state = SchoolSelectState::new();

        for _ in 0..2 {
            run_frame(&ctx, 480.0, 600.0, vec![], |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            });
        }
        let output = run_frame_capture(&ctx, 480.0, 600.0, vec![], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[]);
        });

        let a1 = find_text_pos(&output.shapes, "A1大学").expect("应能找到 A1大学 的文字形状");
        let b1 = find_text_pos(&output.shapes, "B1大学").expect("应能找到 B1大学 的文字形状");
        assert!(
            b1.y > a1.y,
            "B1大学 应竖排在 A1大学 下方, 而不是同一行横排: A1.y={}, B1.y={}",
            a1.y,
            b1.y
        );
        assert!(
            (b1.x - a1.x).abs() < 1.0,
            "同一竖排列表里 B1大学 应与 A1大学 左对齐, x 差: {}",
            (b1.x - a1.x).abs()
        );
    }

    #[test]
    fn pressing_index_bar_bottom_scrolls_last_section_into_small_viewport() {
        let s = scheme();
        let style = SettingsStyle::resolve(false, false);
        let schools = many_section_schools();
        let ctx = egui::Context::default();
        let mut state = SchoolSelectState::new();

        const WIDTH: f32 = 480.0;
        const HEIGHT: f32 = 400.0;
        for _ in 0..2 {
            run_frame(&ctx, WIDTH, HEIGHT, vec![], |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            });
        }
        assert!(state.section_offsets.len() > 20, "应造出二十组以上");

        let bar_x = WIDTH - 16.0;
        run_frame(
            &ctx,
            WIDTH,
            HEIGHT,
            vec![press_at(egui::pos2(bar_x, HEIGHT - 1.0))],
            |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            },
        );
        // 按住索引栏底部一帧后, 再空画两帧(第一帧消费跳转目标, 第二帧捕获
        // 形状做断言)。
        run_frame(&ctx, WIDTH, HEIGHT, vec![], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[]);
        });

        let last_letter = state.section_offsets.last().unwrap().0.clone();
        let last_school_name = schools
            .iter()
            .rev()
            .find(|sc| sc.sort_order_key().starts_with(&format!("{last_letter}|")))
            .map(|sc| sc.name.clone())
            .expect("应能找到最后一组里的学校");

        let output = run_frame_capture(&ctx, WIDTH, HEIGHT, vec![], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[]);
        });
        let header_y = find_text_pos(&output.shapes, &last_letter).map(|p| p.y);
        let school_y = find_text_pos(&output.shapes, &last_school_name).map(|p| p.y);
        let y = header_y
            .or(school_y)
            .expect("最后一组的标题或学校文字应可见");
        assert!(
            (0.0..=HEIGHT).contains(&y),
            "按住索引栏底部后最后一组应落在视口内(0..={HEIGHT}): y={y}"
        );
    }
}
