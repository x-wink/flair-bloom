use super::*;

#[test]
fn only_builtin_guide_and_jx3box_home_are_allowed() {
    assert!(link_allowed(HUAJIAN_GUIDE_URL));
    assert!(link_allowed(JX3BOX_HOME));
    assert!(!link_allowed("https://www.jx3box.com/macro/96984"));
    assert!(!link_allowed("https://example.com/a"));
    assert!(!link_allowed("http://www.jx3box.com/bps/110519"));
}

#[test]
fn xwink_links_share_the_application_domain_policy() {
    assert!(link_allowed("https://xwink.fun/"));
    assert!(link_allowed("https://qzh.xwink.fun/"));
    assert!(link_allowed("https://one.two.xwink.fun/page"));
    assert!(!link_allowed("https://xwink.fun.example.com/"));
    assert!(!link_allowed("http://qzh.xwink.fun/"));
}
