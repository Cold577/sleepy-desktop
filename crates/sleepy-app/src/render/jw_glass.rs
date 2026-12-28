//! 教务登录页液态玻璃抓取条纯决策层(render-1) — 冻结基线 b356e2349:
//! JwImportGlassChrome.kt:106-212(控件标识、分组常量、拖拽钳制纯函数、
//! 拖拽/层级宿主状态)。批二追加 :220-311(长按/拖拽手势纯判定)。
//!
//! 移植边界(报告记录):
//! - 本文件只做纯数据与纯函数决策层,不含任何 egui 绘制、不接鼠标事件、
//!   不做状态机帧推进(弹簧消费/绘制/接线留给后续批次)。
//! - Compose `mutableStateMapOf`/`mutableFloatStateOf` 等响应式容器在 Rust
//!   无对应,改用普通 `HashMap`/`f32` 字段,读写语义逐一对齐。

use std::collections::HashMap;

/// JwImportGlassChrome.kt:106-117 `JwGlassControlId` 十值,逐一对位。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JwGlassControlId {
    Back,
    Address,
    EditUrl,
    Adapter,
    ToggleUa,
    Refresh,
    SchoolName,
    ToggleCollapse,
    HintCard,
    Capture,
}

/// JwImportGlassChrome.kt:119-126 `TOP_ROW_CONTROL_IDS`。
pub const TOP_ROW_CONTROL_IDS: [JwGlassControlId; 6] = [
    JwGlassControlId::Back,
    JwGlassControlId::Address,
    JwGlassControlId::EditUrl,
    JwGlassControlId::Adapter,
    JwGlassControlId::ToggleUa,
    JwGlassControlId::Refresh,
];

/// JwImportGlassChrome.kt:129 `SECOND_ROW_CONTROL_IDS`。
pub const SECOND_ROW_CONTROL_IDS: [JwGlassControlId; 2] = [
    JwGlassControlId::SchoolName,
    JwGlassControlId::ToggleCollapse,
];

/// JwImportGlassChrome.kt:130 `TOOLBAR_CONTROL_IDS` = TOP_ROW + SECOND_ROW。
pub const TOOLBAR_CONTROL_IDS: [JwGlassControlId; 8] = [
    JwGlassControlId::Back,
    JwGlassControlId::Address,
    JwGlassControlId::EditUrl,
    JwGlassControlId::Adapter,
    JwGlassControlId::ToggleUa,
    JwGlassControlId::Refresh,
    JwGlassControlId::SchoolName,
    JwGlassControlId::ToggleCollapse,
];

/// JwImportGlassChrome.kt:131 `CAPTURE_BAR_CONTROL_IDS`。
pub const CAPTURE_BAR_CONTROL_IDS: [JwGlassControlId; 2] =
    [JwGlassControlId::HintCard, JwGlassControlId::Capture];

/// 二维像素偏移量,替代 Compose `Offset`。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GlassOffset {
    pub x: f32,
    pub y: f32,
}

impl GlassOffset {
    pub const ZERO: GlassOffset = GlassOffset { x: 0.0, y: 0.0 };

    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// 二维像素尺寸,替代 Compose `IntSize`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GlassSize {
    pub width: i32,
    pub height: i32,
}

impl GlassSize {
    pub const ZERO: GlassSize = GlassSize {
        width: 0,
        height: 0,
    };

    pub fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

/// JwImportGlassChrome.kt:138-163 `clampJwGlassDragOffset` 纯函数直译。
///
/// 容器或控件任一边 `<=0` 时原样返回 offset(零尺寸不钳制,:147-149)。
/// 四边钳制下限取 `coerceAtLeast(minX/minY)`,即上限过小(容器小于控件+安全区)
/// 时上限被下限顶住,退化为单点钳制(:154-159 行为对位,非额外发明)。
pub fn clamp_jw_glass_drag_offset(
    offset: GlassOffset,
    base_top_left: GlassOffset,
    control_size: GlassSize,
    container_size: GlassSize,
    safe_top: f32,
    safe_bottom: f32,
    safe_start: f32,
    safe_end: f32,
) -> GlassOffset {
    if container_size.width <= 0
        || container_size.height <= 0
        || control_size.width <= 0
        || control_size.height <= 0
    {
        return offset;
    }
    let min_x = safe_start - base_top_left.x;
    let max_x =
        (container_size.width as f32 - safe_end - control_size.width as f32 - base_top_left.x)
            .max(min_x);
    let min_y = safe_top - base_top_left.y;
    let max_y =
        (container_size.height as f32 - safe_bottom - control_size.height as f32 - base_top_left.y)
            .max(min_y);
    GlassOffset {
        x: offset.x.clamp(min_x, max_x),
        y: offset.y.clamp(min_y, max_y),
    }
}

/// JwImportGlassChrome.kt:165-212 `JwGlassDragHostState` 直译。
///
/// Compose 的 `mutableStateMapOf` 响应式读写在此改为普通 `HashMap`,读写语义
/// (`offsetOf`/`setOffset`/`zOrderOf`/`maxZOrderOf`/`bringToFront`/
/// `setDragging`/`isDragging`/`clampOffset`)逐一对位,无额外行为。
#[derive(Debug, Clone, Default)]
pub struct JwGlassDragHostState {
    offsets: HashMap<JwGlassControlId, GlassOffset>,
    z_orders: HashMap<JwGlassControlId, f32>,
    dragging: HashMap<JwGlassControlId, bool>,
    next_z: f32,
    pub container_origin_in_root: GlassOffset,
    pub container_size: GlassSize,
    pub safe_top: f32,
    pub safe_bottom: f32,
    pub safe_start: f32,
    pub safe_end: f32,
}

impl JwGlassDragHostState {
    /// JwImportGlassChrome.kt:172 `nextZ` 初值 1f。
    pub fn new() -> Self {
        Self {
            next_z: 1.0,
            ..Default::default()
        }
    }

    pub fn offset_of(&self, id: JwGlassControlId) -> GlassOffset {
        self.offsets.get(&id).copied().unwrap_or(GlassOffset::ZERO)
    }

    pub fn set_offset(&mut self, id: JwGlassControlId, offset: GlassOffset) {
        self.offsets.insert(id, offset);
    }

    pub fn z_order_of(&self, id: JwGlassControlId) -> f32 {
        self.z_orders.get(&id).copied().unwrap_or(0.0)
    }

    /// JwImportGlassChrome.kt:182 `maxZOrderOf`: 空集合返回 0f。
    pub fn max_z_order_of(&self, ids: &[JwGlassControlId]) -> f32 {
        ids.iter()
            .map(|id| self.z_order_of(*id))
            .fold(None, |acc, v| Some(acc.map_or(v, |a: f32| a.max(v))))
            .unwrap_or(0.0)
    }

    /// JwImportGlassChrome.kt:184-187 `bringToFront`: 先取后加一。
    pub fn bring_to_front(&mut self, id: JwGlassControlId) {
        let z = self.next_z;
        self.z_orders.insert(id, z);
        self.next_z += 1.0;
    }

    pub fn set_dragging(&mut self, id: JwGlassControlId, value: bool) {
        self.dragging.insert(id, value);
    }

    pub fn is_dragging(&self, id: JwGlassControlId) -> bool {
        self.dragging.get(&id).copied().unwrap_or(false)
    }

    /// JwImportGlassChrome.kt:206-212 `clampOffset`: 转调模块级纯函数。
    pub fn clamp_offset(
        &self,
        offset: GlassOffset,
        base_top_left: GlassOffset,
        control_size: GlassSize,
    ) -> GlassOffset {
        clamp_jw_glass_drag_offset(
            offset,
            base_top_left,
            control_size,
            self.container_size,
            self.safe_top,
            self.safe_bottom,
            self.safe_start,
            self.safe_end,
        )
    }
}
