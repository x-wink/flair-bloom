//! 协议同意 / 检查更新 / 支持&帮助 / 退出。

use tauri::{AppHandle, Manager, State};
use tauri_plugin_store::StoreExt;
use tracing::{info, warn};

use crate::bootstrap::{
    agreement::AGREEMENT_VERSION,
    update::{check_and_download, check_with_fallback, CheckTrigger, UpdateLock},
};

pub(crate) const PENDING_UPDATE_DIR: &str = "pending_update";
pub(crate) const CLOSE_BEHAVIOR_KEY: &str = "closeBehavior";

const SUPPORT_URL: &str = "https://qzh.xwink.fun/#support";
/// 历史保留的 QQ 邮箱网页路由（关于页已改为一键复制 `support@xwink.fun`，保留此目标以兼容旧调用）。
const QQ_MAIL_URL: &str = "https://mail.qq.com/";

// 统一在后端校验域名，让各个入口复用同一规则，避免子域名逐个登记或前端自行放行。
#[tauri::command]
pub fn open_link(target: String) -> Result<(), String> {
    shell_open(&resolve_link(&target)?)
}

fn resolve_link(target: &str) -> Result<String, String> {
    let link = match target {
        "support" => SUPPORT_URL,
        "membership" => super::license::MEMBERSHIP_TERMS_URL,
        "mail" => QQ_MAIL_URL,
        "jx3box" => super::jx3::JX3BOX_HOME,
        _ => {
            return xwink_url(target)
                .map(|url| url.to_string())
                .ok_or_else(|| "仅支持 xwink.fun 及其子域名的 HTTPS 链接".into());
        }
    };
    Ok(link.to_owned())
}

pub(crate) fn xwink_url(link: &str) -> Option<tauri::Url> {
    if link.chars().any(char::is_control) {
        return None;
    }
    let url = tauri::Url::parse(link).ok()?;
    let host = url.host_str()?;
    if url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && (host == "xwink.fun" || host.ends_with(".xwink.fun"))
    {
        Some(url)
    } else {
        None
    }
}

pub(crate) fn shell_open(link: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        // 走 ShellExecute 交给协议处理器（默认浏览器），锚点原样带过去
        let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        let (verb, target) = (wide("open"), wide(link));
        // SAFETY: verb、target 是以 0 结尾的 UTF-16 串，活到调用返回；其余参数按文档可为空
        let code = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        } as isize;
        // 文档约定：返回值大于 32 才算成功
        if code <= 32 {
            return Err(format!("没有能打开它的程序（错误码 {code}）"));
        }
    }
    #[cfg(not(windows))]
    {
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        std::process::Command::new(opener)
            .arg(link)
            .spawn()
            .map_err(|e| format!("无法打开: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
pub fn needs_agreement(app: AppHandle) -> Result<bool, String> {
    let store = app
        .store(crate::STORE_PATH)
        .map_err(|e| format!("无法读取存储: {e}"))?;
    let agreed = store
        .get("agreed")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let version = store
        .get("agreement_version")
        .and_then(|v| v.as_str().map(|s| s.to_string()));
    Ok(!agreed || version.as_deref() != Some(AGREEMENT_VERSION))
}

#[tauri::command]
pub fn agree_license(app: AppHandle) -> Result<(), String> {
    let store = app
        .store(crate::STORE_PATH)
        .map_err(|e| format!("无法读取存储: {e}"))?;
    store.set("agreed", serde_json::json!(true));
    store.set("agreed_at", serde_json::json!(now_secs()));
    store.set("agreement_version", serde_json::json!(AGREEMENT_VERSION));
    store.set(
        "app_version_at_agree",
        serde_json::json!(env!("CARGO_PKG_VERSION")),
    );
    store.save().map_err(|e| format!("保存协议状态失败: {e}"))?;
    crate::insights::activate(&app);
    Ok(())
}

/// 这次启动该不该按设置自动开全局，判定见 [`crate::bootstrap::startup::should_auto_enable_on_start`]。
/// 面板在启动收尾与同意协议后各问一次，答「该」就走用户点开关的同一条路径打开。
#[tauri::command]
pub fn should_auto_enable_on_start(app: AppHandle) -> bool {
    let need_agreement = crate::bootstrap::agreement::check_agreement(&app);
    crate::bootstrap::startup::should_auto_enable_on_start(&app, need_agreement)
}

fn parse_close_behavior(value: Option<&str>) -> Result<Option<&'static str>, String> {
    match value {
        None => Ok(None),
        Some("exit") => Ok(Some("exit")),
        Some("minimize") => Ok(Some("minimize")),
        Some(other) => Err(format!("无效的关闭行为偏好：{other}")),
    }
}

fn normalize_stored_close_behavior(value: Option<serde_json::Value>) -> Option<String> {
    match value.and_then(|v| v.as_str().map(str::to_owned)).as_deref() {
        Some("exit") => Some("exit".to_string()),
        Some("minimize") => Some("minimize".to_string()),
        _ => None,
    }
}

fn persist_close_behavior(app: &AppHandle, behavior: Option<&str>) -> Result<(), String> {
    let normalized = parse_close_behavior(behavior)?;
    let store = app
        .store(crate::STORE_PATH)
        .map_err(|e| format!("无法读取存储: {e}"))?;
    match normalized {
        Some(value) => store.set(CLOSE_BEHAVIOR_KEY, serde_json::json!(value)),
        None => {
            let _ = store.delete(CLOSE_BEHAVIOR_KEY);
        }
    }
    store
        .save()
        .map_err(|e| format!("保存关闭行为偏好失败: {e}"))?;
    info!("关闭行为偏好已保存：{}", normalized.unwrap_or("每次询问"));
    Ok(())
}

/// 读取关闭按钮偏好（`"exit"` / `"minimize"` / `None` 表示每次询问）。
#[tauri::command]
pub fn get_close_behavior(app: AppHandle) -> Result<Option<String>, String> {
    let store = app
        .store(crate::STORE_PATH)
        .map_err(|e| format!("无法读取存储: {e}"))?;
    Ok(normalize_stored_close_behavior(
        store.get(CLOSE_BEHAVIOR_KEY),
    ))
}

/// 保存或清空关闭按钮偏好；直接由后端写入并同步刷盘，避免退出前经过多层前端异步存储调用丢写。
#[tauri::command]
pub fn set_close_behavior(app: AppHandle, behavior: Option<String>) -> Result<(), String> {
    if let Err(e) = persist_close_behavior(&app, behavior.as_deref()) {
        warn!("{e}");
        return Err(e);
    }
    Ok(())
}

/// 浮窗"放大"按钮 / 其它呼出入口：显示主面板并隐藏浮窗。
#[tauri::command]
pub fn show_main_panel(app: AppHandle) {
    crate::enter_panel_mode(&app);
}

/// 主面板"最小化到浮窗"：隐藏主面板并显示常驻浮窗。
#[tauri::command]
pub fn minimize_to_float(app: AppHandle) {
    crate::enter_float_mode(&app);
}

/// 退出应用。勾选「记住我的选择」时把偏好随退出命令一并交给后端，确保在停引擎退出进程前同步刷盘。
#[tauri::command]
pub fn exit_app(app: AppHandle, remember_close_behavior: Option<String>) {
    info!("收到退出请求（记住关闭行为：{remember_close_behavior:?}）");
    if let Some(ref behavior) = remember_close_behavior {
        if let Err(e) = persist_close_behavior(&app, Some(behavior.as_str())) {
            warn!("退出前保存关闭行为偏好失败: {e}");
        }
    }
    crate::shutdown_and_exit(&app);
}

/// 开机自启开关。取设定值而不是取反：界面上三个启动开关互斥，关掉另一个时必须能明确地
/// 置为 false——取反会在连点里把刚关掉的那个又打开。返回落定后的真实状态。
#[tauri::command]
pub fn set_autostart(app: AppHandle, enabled: bool) -> Result<bool, String> {
    use tauri_plugin_autostart::ManagerExt;
    let launch = app.autolaunch();
    if enabled {
        launch
            .enable()
            .map_err(|e| format!("启用开机自启失败: {e}"))?;
    } else {
        launch
            .disable()
            .map_err(|e| format!("禁用开机自启失败: {e}"))?;
    }
    Ok(launch.is_enabled().unwrap_or(enabled))
}

/// 「以管理员模式启动」开关：给当前 exe 打上 / 去掉兼容性标志。
///
/// 游戏模式（Interception）和网吧模式（DD 驱动）必须以管理员运行，否则每次都要点一次「提权重启」。
/// 与开机自启的互斥由前端保证：`HKCU\Run` 拉起需要提权的程序会被系统直接拦下，
/// 两个都开等于开机根本不启动，而且没有任何提示。
/// 取设定值而不是取反：互斥时前端要能明确地把它关掉。
///
/// 注册表是生效的那一份，settings.json 只记用户意图，供 `bootstrap::startup::apply_run_as_admin`
/// 在标志被更新抹掉后自愈；意图写失败不算切换失败，标志本身已经生效了。
#[tauri::command]
pub fn set_run_as_admin(app: AppHandle, enabled: bool) -> Result<(), String> {
    let exe = current_exe_path()?;
    win_sysinfo::run_as_admin::set_enabled(&exe, enabled)?;
    if let Err(e) = remember_run_as_admin(&app, enabled) {
        warn!("记录管理员启动意图失败: {e}");
    }
    info!(
        "以管理员模式启动：{}",
        if enabled { "已开启" } else { "已关闭" }
    );
    Ok(())
}

fn remember_run_as_admin(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let store = app
        .store(crate::STORE_PATH)
        .map_err(|e| format!("无法读取存储: {e}"))?;
    store.set(
        crate::bootstrap::startup::RUN_AS_ADMIN_KEY,
        serde_json::json!(enabled),
    );
    store.save().map_err(|e| format!("{e}"))
}

/// 当前 exe 路径。注册表里的值名要与资源管理器写入的一致，verbatim 前缀必须去掉。
pub(crate) fn current_exe_path() -> Result<String, String> {
    std::env::current_exe()
        .map(|path| {
            win_driver::path_util::strip_verbatim(path)
                .to_string_lossy()
                .into_owned()
        })
        .map_err(|e| format!("无法获取程序路径: {e}"))
}

/// 用户主动检查更新：一律走「检查 → 下载 → 弹公告」，与「自动更新」开关无关——
/// 开关只决定启动时要不要自动下载，用户点了就是表达了要更新的意图。
#[tauri::command]
pub async fn check_update(app: AppHandle, lock: State<'_, UpdateLock>) -> Result<(), String> {
    let _guard = lock.acquire().ok_or("更新正在进行中")?;
    check_and_download(&app, CheckTrigger::Manual).await
}

/// 立即安装已下载的更新包。安装器会接管并重启应用，正常路径下本命令不返回。
#[tauri::command]
pub async fn apply_pending_update(
    app: AppHandle,
    lock: State<'_, UpdateLock>,
) -> Result<(), String> {
    let _guard = lock.acquire().ok_or("更新正在进行中")?;
    if try_apply_pending_update(&app).await {
        Ok(())
    } else {
        Err("没有可安装的更新包，或安装未能启动".to_string())
    }
}

/// 检查待安装包并在版本匹配时立即安装（应用将自动重启）。
/// 返回 true 表示安装已触发。
pub async fn try_apply_pending_update(app: &AppHandle) -> bool {
    let dir = match app
        .path()
        .app_local_data_dir()
        .map(|d| d.join(PENDING_UPDATE_DIR))
    {
        Ok(d) => d,
        Err(e) => {
            warn!("无法获取应用数据目录: {}", e);
            return false;
        }
    };

    let installer_path = dir.join("installer");
    let version_path = dir.join("version");

    if !installer_path.exists() || !version_path.exists() {
        return false;
    }

    let saved_version = match std::fs::read_to_string(&version_path) {
        Ok(v) => v.trim().to_string(),
        Err(e) => {
            warn!("读取待安装版本失败: {}", e);
            return false;
        }
    };

    if version_ge(env!("CARGO_PKG_VERSION"), &saved_version) {
        info!(
            "待安装版本 {} 已过期（当前 {}），清理",
            saved_version,
            env!("CARGO_PKG_VERSION")
        );
        let _ = std::fs::remove_dir_all(&dir);
        return false;
    }

    let saved_bytes = match std::fs::read(&installer_path) {
        Ok(b) => b,
        Err(e) => {
            warn!("读取安装包文件失败: {}", e);
            return false;
        }
    };

    let update = match check_with_fallback(app).await {
        Ok(Some(u)) if u.version == saved_version => u,
        Ok(Some(u)) => {
            info!(
                "服务器版本 {} 与已下载版本 {} 不匹配，清理旧安装包",
                u.version, saved_version
            );
            let _ = std::fs::remove_dir_all(&dir);
            return false;
        }
        Ok(None) => {
            info!("服务器端无可用更新，清理待安装包 {}", saved_version);
            let _ = std::fs::remove_dir_all(&dir);
            return false;
        }
        Err(e) => {
            warn!("检查更新失败，待安装包保留下次重试: {}", e);
            return false;
        }
    };

    // 安装包已经在本地，install 不走网络，不需要改写下载地址
    match update.install(saved_bytes) {
        Ok(_) => {
            info!("更新安装完成，应用即将重启");
            let _ = std::fs::remove_dir_all(&dir);
            true
        }
        Err(e) => {
            warn!("安装更新失败: {}", e);
            false
        }
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("系统时钟早于 UNIX epoch")
        .as_secs()
}

fn version_ge(a: &str, b: &str) -> bool {
    let parse = |s: &str| -> Vec<u32> { s.split('.').filter_map(|p| p.parse().ok()).collect() };
    parse(a) >= parse(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xwink_root_and_nested_subdomains_open_without_individual_registration() {
        for target in [
            "https://xwink.fun/",
            "https://app.xwink.fun/flair-bloom/",
            "https://one.two.xwink.fun/page?from=app#details",
            "https://APP.XWINK.FUN/",
        ] {
            let actual = resolve_link(target).unwrap();
            assert_eq!(actual, tauri::Url::parse(target).unwrap().to_string());
        }
    }

    #[test]
    fn external_domains_credentials_and_other_protocols_are_rejected() {
        for target in [
            "https://example.com/",
            "https://evilxwink.fun/",
            "https://xwink.fun.example.com/",
            "https://xwink.fun@example.com/",
            "https://user:password@app.xwink.fun/",
            "http://app.xwink.fun/",
            "file:///xwink.fun/",
            "javascript:alert('xwink.fun')",
            "//app.xwink.fun/",
            "https://app.xwink.fun/\n",
        ] {
            assert!(resolve_link(target).is_err(), "不应放行 {target:?}");
        }
    }

    #[test]
    fn existing_named_targets_keep_their_destinations() {
        for (target, expected) in [
            ("support", SUPPORT_URL),
            ("mail", QQ_MAIL_URL),
            ("membership", super::super::license::MEMBERSHIP_TERMS_URL),
            ("jx3box", super::super::jx3::JX3BOX_HOME),
        ] {
            assert_eq!(resolve_link(target).unwrap(), expected);
        }
        assert!(resolve_link("unknown").is_err());
    }

    #[test]
    fn close_behavior_validation_accepts_known_modes_and_rejects_invalid_values() {
        assert_eq!(parse_close_behavior(None).unwrap(), None);
        assert_eq!(parse_close_behavior(Some("exit")).unwrap(), Some("exit"));
        assert_eq!(
            parse_close_behavior(Some("minimize")).unwrap(),
            Some("minimize")
        );
        assert!(parse_close_behavior(Some("quit")).is_err());
        assert!(parse_close_behavior(Some("")).is_err());

        assert_eq!(
            normalize_stored_close_behavior(Some(serde_json::json!("exit"))).as_deref(),
            Some("exit")
        );
        assert_eq!(
            normalize_stored_close_behavior(Some(serde_json::json!("minimize"))).as_deref(),
            Some("minimize")
        );
        assert_eq!(
            normalize_stored_close_behavior(Some(serde_json::json!("invalid"))),
            None
        );
        assert_eq!(normalize_stored_close_behavior(None), None);
    }
}
