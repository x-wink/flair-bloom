//! 花间攻略与宏外链放行：开源社区版仅轻量内置轻尘授权的花间攻略，不再从站点拉取专栏数据。

pub(crate) const JX3BOX_HOME: &str = "https://www.jx3box.com/";
pub(crate) const HUAJIAN_GUIDE_URL: &str = "https://www.jx3box.com/bps/110519";

fn link_allowed(url: &str) -> bool {
    super::app::xwink_url(url).is_some() || url == HUAJIAN_GUIDE_URL || url == JX3BOX_HOME
}

#[tauri::command]
pub fn open_jx3_link(url: String) -> Result<(), String> {
    if let Some(link) = super::app::xwink_url(&url) {
        return super::app::shell_open(link.as_str());
    }
    if !link_allowed(&url) {
        return Err("这个链接不在花间攻略的允许列表里".into());
    }
    super::app::shell_open(&url)
}

#[cfg(test)]
#[path = "jx3_tests.rs"]
mod tests;
