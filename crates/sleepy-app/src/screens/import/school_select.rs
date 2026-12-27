//! C05a: 学校选择页状态模型 (SchoolSelectScreen.kt 主干子集直译)。
//! Android parity: com/lingion/sleepy/ui/screen/imports/SchoolSelectScreen.kt
//! (baseline b356e2349), 消费 PR 41 已移植的 sleepy-jw 纯逻辑
//! (catalog/school_sections/school_search/school_recent)。
//!
//! 范围说明(G04-28/G04-30/G04-31 补审): 本批只移植搜索框 + 最近导入 +
//! 字母分节 + 空结果这条主干。同城推荐卡(PossibleSchoolsCard, 依赖定位
//! 权限)与自定义教务 URL 直连行不在本批移植范围内——它们不是 PR 41 已
//! 落地的纯逻辑, 留给后续批次单独核对安卓行为后再移植, 避免本批"做了
//! 比安卓源码更多的事"。
//!
//! 本层只做 UI 状态模型, 不含任何绘制; 渲染消费见
//! `crate::render::school_select`。

use sleepy_jw::catalog::School;
use sleepy_jw::school_recent;
use sleepy_jw::school_search::SchoolSearchIndex;
use sleepy_jw::school_sections::{group_by_letter, SchoolSection};

/// 选校页会话态 (searchValue rememberSaveable 对位)。
#[derive(Debug, Default, Clone)]
pub struct SchoolSelectState {
    pub query: String,
}

impl SchoolSelectState {
    pub fn new() -> Self {
        Self::default()
    }
}

/// 选校页对外产出的唯一动作: 用户点中一所可导入的学校。
#[derive(Debug, Clone)]
pub enum SchoolSelectAction {
    SchoolSelected(School),
}

/// `val filtered = searchIndex.search(query)` 直译, 每帧按当前查询重算
/// (调用方按需 remember/缓存, 本函数保持无状态纯函数)。
pub fn filtered_schools(query: &str, schools: &[School]) -> Vec<School> {
    SchoolSearchIndex::new(schools).search(query)
}

/// `val sections = groupByLetter(filtered)` 直译: 不论是否在搜索, 过滤
/// 结果恒按字母分组(安卓只在 `showIndexBar` 上区分有无搜索, 分组本身与
/// 查询是否为空无关——这一点容易被误读成"搜索时不分组", 特此注明)。
pub fn sections_for(filtered: &[School]) -> Vec<SchoolSection> {
    group_by_letter(filtered)
}

/// `RecentJwSchools.resolve` 消费面, 限 `MAX_ENTRIES`(3)条。
pub fn recent_schools(keys: &[String], schools: &[School]) -> Vec<School> {
    school_recent::resolve(keys, schools, school_recent::MAX_ENTRIES)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn school(sort_key: &str, name: &str, url: &str) -> School {
        let mut s = School::new(sort_key, name, url, Some("shuwei_m"));
        s.sort_key_full = sort_key.to_string();
        s.catalog_id = name.to_string();
        s
    }

    #[test]
    fn empty_query_groups_all_schools_by_letter() {
        let schools = vec![
            school(
                "haerbingongchengdaxue",
                "哈尔滨工程大学",
                "https://a.example",
            ),
            school("beijingdaxue", "北京大学", "https://b.example"),
        ];
        let filtered = filtered_schools("", &schools);
        assert_eq!(filtered.len(), 2, "空查询原样返回全部, 不过滤");
        let sections = sections_for(&filtered);
        let letters: Vec<&str> = sections.iter().map(|s| s.letter.as_str()).collect();
        assert_eq!(letters, vec!["B", "H"], "按首字母分组且保持字典序");
    }

    #[test]
    fn non_empty_query_still_groups_filtered_results_by_letter() {
        // G04-28 补审注记: 安卓 `sections` 恒对 `filtered` 分组, 搜索时
        // 只是不显示右侧字母索引栏(showIndexBar), 分组本身不受影响。
        let schools = vec![
            school(
                "haerbingongchengdaxue",
                "哈尔滨工程大学",
                "https://a.example",
            ),
            school("beijingdaxue", "北京大学", "https://b.example"),
        ];
        let filtered = filtered_schools("ha", &schools);
        assert_eq!(filtered.len(), 1);
        let sections = sections_for(&filtered);
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].letter, "H");
    }

    #[test]
    fn recent_schools_caps_at_three_and_keeps_order() {
        let schools: Vec<School> = ["甲", "乙", "丙", "丁"]
            .iter()
            .map(|n| school(n, n, "https://x.example"))
            .collect();
        let keys: Vec<String> = schools.iter().map(|s| s.stable_key()).collect();
        let resolved = recent_schools(&keys, &schools);
        assert_eq!(resolved.len(), 3, "MAX_ENTRIES=3");
        assert_eq!(resolved[0].name, "甲");
        assert_eq!(resolved[2].name, "丙");
    }

    #[test]
    fn recent_schools_skips_delisted_keys_without_gaps() {
        let schools: Vec<School> = ["甲", "乙"]
            .iter()
            .map(|n| school(n, n, "https://x.example"))
            .collect();
        let keys = vec!["下架学校".to_string(), schools[0].stable_key()];
        let resolved = recent_schools(&keys, &schools);
        assert_eq!(resolved.len(), 1, "已下架 key 跳过, 不留占位");
        assert_eq!(resolved[0].name, "甲");
    }
}
