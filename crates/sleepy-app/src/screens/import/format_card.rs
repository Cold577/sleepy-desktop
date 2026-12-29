//! screens-5 导入支持格式卡决策模型 (ImportSheet.kt:1178-1183 ImportFormat,
//! :1097-1175 FormatRow 消费的行序/键)。本层只给枚举与键, 纯决策, 禁 GUI。
//! 行序按 2026-12-29 用户定令(页面展示序, 对位 :962-994 SupportedFormatsGrouped
//! 的 rows 列表字面量序, 安卓源码里的 private enum class 声明序与此不同,
//! 展示序才是真源)。

/// 支持格式标识 — "支持格式"卡片 6 行, 详情弹窗(本步未画)按它取 strings。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportFormat {
    Plain,
    WakeupShare,
    WakeupJson,
    Ics,
    Csv,
    Html,
}

impl ImportFormat {
    /// 展示序(用户定令固定序): PLAIN、WAKEUP_SHARE、WAKEUP_JSON、ICS、CSV、HTML。
    pub const ALL: [ImportFormat; 6] = [
        ImportFormat::Plain,
        ImportFormat::WakeupShare,
        ImportFormat::WakeupJson,
        ImportFormat::Ics,
        ImportFormat::Csv,
        ImportFormat::Html,
    ];

    /// 名称文案键(strings.xml format_*)。
    pub fn name_key(self) -> &'static str {
        match self {
            ImportFormat::Plain => "format_plain",
            ImportFormat::WakeupShare => "format_wakeup_share",
            ImportFormat::WakeupJson => "format_wakeup_json",
            ImportFormat::Ics => "format_ics",
            ImportFormat::Csv => "format_csv",
            ImportFormat::Html => "format_html",
        }
    }

    /// 说明文案键(strings.xml format_*_desc, WAKEUP_SHARE/JSON 分走
    /// format_wakeup_desc/format_json_desc, 非 *_share_desc/*_json_desc)。
    pub fn desc_key(self) -> &'static str {
        match self {
            ImportFormat::Plain => "format_plain_desc",
            ImportFormat::WakeupShare => "format_wakeup_desc",
            ImportFormat::WakeupJson => "format_json_desc",
            ImportFormat::Ics => "format_ics_desc",
            ImportFormat::Csv => "format_csv_desc",
            ImportFormat::Html => "format_html_desc",
        }
    }

    /// dbgTag 后缀(:968-975 import_format#<name>, 安卓枚举常量名)。
    pub fn dbg_name(self) -> &'static str {
        match self {
            ImportFormat::Plain => "PLAIN",
            ImportFormat::WakeupShare => "WAKEUP_SHARE",
            ImportFormat::WakeupJson => "WAKEUP_JSON",
            ImportFormat::Ics => "ICS",
            ImportFormat::Csv => "CSV",
            ImportFormat::Html => "HTML",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_order_matches_user_decree() {
        let dbg: Vec<&str> = ImportFormat::ALL.iter().map(|f| f.dbg_name()).collect();
        assert_eq!(
            dbg,
            ["PLAIN", "WAKEUP_SHARE", "WAKEUP_JSON", "ICS", "CSV", "HTML"]
        );
    }

    #[test]
    fn keys_are_distinct() {
        let mut keys: Vec<&str> = ImportFormat::ALL.iter().map(|f| f.name_key()).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), 6);
    }
}
