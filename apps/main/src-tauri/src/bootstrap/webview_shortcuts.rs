use tauri::{AppHandle, Manager};
use webview2_com::{
    AcceleratorKeyPressedEventHandler,
    Microsoft::Web::WebView2::Win32::ICoreWebView2AcceleratorKeyPressedEventArgs2,
};
use windows::core::Interface;

pub fn setup(app: &AppHandle) {
    for window in app.webview_windows().into_values() {
        let label = window.label().to_owned();
        if let Err(error) = window.with_webview(move |webview| {
            let handler = AcceleratorKeyPressedEventHandler::create(Box::new(|_, args| {
                if let Some(args) = args.and_then(|args| {
                    args.cast::<ICoreWebView2AcceleratorKeyPressedEventArgs2>()
                        .ok()
                }) {
                    // SAFETY: 参数由 WebView2 在控制器线程传入，生命周期覆盖本次回调。
                    // 每次按键禁用浏览器动作，从首个页面生效，并继续将事件送入页面。
                    unsafe { args.SetIsBrowserAcceleratorKeyEnabled(false)? };
                }
                Ok(())
            }));
            let mut token = 0;
            // SAFETY: 在控制器线程注册，WebView2 随控制器销毁释放此回调。
            if let Err(error) = unsafe {
                webview
                    .controller()
                    .add_AcceleratorKeyPressed(&handler, &mut token)
            } {
                tracing::warn!("设置 WebView 键盘快捷键失败（{label}）：{error}");
            }
        }) {
            tracing::warn!(
                "派发 WebView 键盘快捷键设置失败（{}）：{error}",
                window.label()
            );
        }
    }
}
