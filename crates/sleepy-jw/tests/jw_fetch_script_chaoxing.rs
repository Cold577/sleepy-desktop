//! `JwWebViewLoginScreen.kt:1660-1803` `CHAOXING_FETCH_JS` 逐字节移植锁:
//! 断言脚本内与安卓常量来源一一对应的特征标记(端点名/回调名), 字节原样
//! 落地由 `include_str!` 保证, 本测试只验证没有在移植中遗漏或误改关键
//! 常量名/端点。

use sleepy_jw::parsers::chaoxing::FETCH_JS;

#[test]
fn chaoxing_fetch_js_matches_android_endpoints_and_callback() {
    assert!(FETCH_JS.contains("window.__sleepyBridge.onWiseduResult"));
    assert!(FETCH_JS.contains("/api/getMenuList"));
    assert!(FETCH_JS.contains("/pkgl/xskb/queryKbForGrdb?sf_request_type=ajax"));
    assert!(FETCH_JS.contains("/pkgl/xskb/queryKbForXsd"));
    assert!(FETCH_JS.contains("/pkgl/xskb/sdpkkbList"));
    assert!(FETCH_JS.contains("/xsd/pkgl/xskb/sdpkkbList"));
    assert!(FETCH_JS.contains("/api/getZclistByXnxq?xnxq="));
    assert!(FETCH_JS.contains("jcsjszList"));
    assert!(FETCH_JS.contains("casloginform|统一身份认证|会话已过期|session timeout"));
    assert!(FETCH_JS.contains("采集期间页面或学期已改变，请重新导入"));
}
