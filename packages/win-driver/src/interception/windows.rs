use std::{
    ffi::{OsStr, OsString},
    fs::{self, OpenOptions},
    io,
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        fs::OpenOptionsExt,
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::Command,
    ptr,
};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND,
        ERROR_SHARING_VIOLATION, ERROR_SUCCESS, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0,
    },
    Storage::FileSystem::{
        MoveFileExW, QueryDosDeviceW, FILE_SHARE_READ, MOVEFILE_DELAY_UNTIL_REBOOT,
    },
    System::{
        Registry::{
            RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegGetValueW, RegOpenKeyExW,
            RegSetValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_MULTI_SZ,
            REG_OPTION_NON_VOLATILE, REG_OPTION_VOLATILE, REG_SZ, RRF_NOEXPAND, RRF_RT_REG_DWORD,
            RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_MULTI_SZ, RRF_RT_REG_SZ,
        },
        SystemInformation::GetSystemDirectoryW,
        Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject, CREATE_NO_WINDOW},
    },
};

use super::{
    can_install_now, configuration, pending_file_path, service_ready, Configuration, DriverSide,
    Operation, Outcome, Restart, State, INSTALLER_SHA256,
};
use crate::{
    elevation::{is_process_elevated, run_elevated_exe_capture},
    path_util::strip_verbatim,
};

const MACHINE_KEY: &str = r"SOFTWARE\fun.xwink.flairbloom\Interception";
const BOOT_KEY: &str = r"SOFTWARE\fun.xwink.flairbloom\Interception\Restart";
const SESSION_MANAGER: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager";
const CLASS_ROOT: &str = r"SYSTEM\CurrentControlSet\Control\Class";
const SERVICES: &str = r"SYSTEM\CurrentControlSet\Services";

struct Driver {
    name: &'static str,
    class: &'static str,
    display: &'static str,
    sha256: &'static str,
}

const DRIVERS: [Driver; 2] = [
    Driver {
        name: "keyboard",
        class: "{4d36e96b-e325-11ce-bfc1-08002be10318}",
        display: "Keyboard Upper Filter Driver",
        sha256: "2CB5EC142CFAC879BCE4A2F9549258DB972AEBBD24F4551B6B748B464EB7DBA9",
    },
    Driver {
        name: "mouse",
        class: "{4d36e96f-e325-11ce-bfc1-08002be10318}",
        display: "Mouse Upper Filter Driver",
        sha256: "0F12D47D01864CA5E1EB663A52B3D2C060521E57B68FF99D70E7F01506E400F9",
    },
];

fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(Some(0)).collect()
}

fn missing(code: u32) -> bool {
    matches!(code, ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND)
}

fn check(code: u32) -> io::Result<()> {
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(code as i32))
    }
}

struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: 句柄来自成功的注册表打开操作。
        unsafe { RegCloseKey(self.0) };
    }
}

impl Key {
    fn open(path: &str, access: u32) -> io::Result<Option<Self>> {
        let mut handle = ptr::null_mut();
        // SAFETY: 路径以 NUL 终止，句柄缓冲区可写。
        let code = unsafe {
            RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                wide(path).as_ptr(),
                0,
                access,
                &mut handle,
            )
        };
        if missing(code) {
            return Ok(None);
        }
        check(code)?;
        Ok(Some(Self(handle)))
    }

    fn create(path: &str, volatile: bool) -> io::Result<Self> {
        let mut handle = ptr::null_mut();
        let options = if volatile {
            REG_OPTION_VOLATILE
        } else {
            REG_OPTION_NON_VOLATILE
        };
        // SAFETY: 路径以 NUL 终止，句柄缓冲区可写。
        check(unsafe {
            RegCreateKeyExW(
                HKEY_LOCAL_MACHINE,
                wide(path).as_ptr(),
                0,
                ptr::null(),
                options,
                KEY_SET_VALUE,
                ptr::null(),
                &mut handle,
                ptr::null_mut(),
            )
        })?;
        Ok(Self(handle))
    }

    fn read(&self, name: &str, flags: u32) -> io::Result<Option<Vec<u8>>> {
        let name = wide(name);
        let mut size = 0;
        // SAFETY: 先查询长度，再用返回长度分配缓冲区。
        let code = unsafe {
            RegGetValueW(
                self.0,
                ptr::null(),
                name.as_ptr(),
                flags,
                ptr::null_mut(),
                ptr::null_mut(),
                &mut size,
            )
        };
        if missing(code) {
            return Ok(None);
        }
        check(code)?;
        if size > 65_536 {
            return Err(io::Error::other("注册表值过长"));
        }
        let mut data = vec![0u8; size as usize];
        // SAFETY: data 的长度为 size，Windows 负责检查是否需要更多字节。
        check(unsafe {
            RegGetValueW(
                self.0,
                ptr::null(),
                name.as_ptr(),
                flags,
                ptr::null_mut(),
                data.as_mut_ptr().cast(),
                &mut size,
            )
        })?;
        data.truncate(size as usize);
        Ok(Some(data))
    }

    fn words(&self, name: &str, flags: u32) -> io::Result<Vec<String>> {
        self.read(name, flags)?.map_or_else(
            || Ok(Vec::new()),
            |bytes| {
                let (chunks, remainder) = bytes.as_chunks::<2>();
                if !remainder.is_empty() {
                    return Err(io::Error::other("注册表字符串长度无效"));
                }
                let units: Vec<_> = chunks.iter().copied().map(u16::from_le_bytes).collect();
                units
                    .split(|unit| *unit == 0)
                    .filter(|value| !value.is_empty())
                    .map(|value| String::from_utf16(value).map_err(io::Error::other))
                    .collect()
            },
        )
    }

    fn string(&self, name: &str) -> io::Result<Option<String>> {
        Ok(self
            .words(name, RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND)?
            .into_iter()
            .next())
    }

    fn dword(&self, name: &str) -> io::Result<Option<u32>> {
        self.read(name, RRF_RT_REG_DWORD)?
            .map(|bytes| {
                bytes
                    .as_slice()
                    .try_into()
                    .map(u32::from_le_bytes)
                    .map_err(io::Error::other)
            })
            .transpose()
    }

    fn write(&self, name: &str, kind: u32, data: &[u16]) -> io::Result<()> {
        // SAFETY: 路径和数据指针在调用期间有效，长度按字节传递。
        check(unsafe {
            RegSetValueExW(
                self.0,
                wide(name).as_ptr(),
                0,
                kind,
                data.as_ptr().cast(),
                std::mem::size_of_val(data) as u32,
            )
        })
    }
}

fn delete_key(path: &str) -> io::Result<()> {
    // SAFETY: 路径以 NUL 终止。
    let code = unsafe { RegDeleteTreeW(HKEY_LOCAL_MACHINE, wide(path).as_ptr()) };
    if missing(code) {
        Ok(())
    } else {
        check(code)
    }
}

fn system_drivers() -> io::Result<PathBuf> {
    let mut buffer = vec![0; 32_768];
    // SAFETY: 缓冲区足够容纳 Windows 系统路径并可写。
    let written = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) };
    if written == 0 || written as usize >= buffer.len() {
        return Err(io::Error::last_os_error());
    }
    Ok(PathBuf::from(OsString::from_wide(&buffer[..written as usize])).join("drivers"))
}

fn class_path(driver: &Driver) -> String {
    format!(r"{CLASS_ROOT}\{}", driver.class)
}
fn service_path(driver: &Driver) -> String {
    format!(r"{SERVICES}\{}", driver.name)
}

fn class_key(driver: &Driver, access: u32) -> io::Result<Key> {
    Key::open(&class_path(driver), access)?.ok_or_else(|| io::Error::other("设备类注册表项不存在"))
}

fn known_path(value: &str, file: &Path, driver: &Driver) -> bool {
    let actual = value.trim().trim_matches('"').to_lowercase();
    let actual = actual
        .strip_prefix(r"\??\")
        .or_else(|| actual.strip_prefix(r"\\?\"))
        .unwrap_or(&actual);
    let relative = format!(r"system32\drivers\{}.sys", driver.name);
    actual == file.to_string_lossy().to_lowercase()
        || actual == relative
        || actual == format!(r"\systemroot\{relative}")
        || actual == format!(r"%systemroot%\{relative}")
}

fn side(driver: &Driver, directory: &Path) -> io::Result<(DriverSide, bool, String)> {
    let file = directory.join(format!("{}.sys", driver.name));
    let hash = match fs::symlink_metadata(&file) {
        Ok(metadata) if metadata.is_file() && !metadata.is_symlink() => {
            Some(resource_integrity::sha256_file_hex(&file)?)
        }
        Ok(_) => Some("非普通驱动文件".into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    let known_file = hash.as_deref() == Some(driver.sha256);
    let service = Key::open(&service_path(driver), KEY_QUERY_VALUE)?;
    let (image, display, kind, start) = match &service {
        Some(key) => (
            key.string("ImagePath")?,
            key.string("DisplayName")?,
            key.dword("Type")?,
            key.dword("Start")?,
        ),
        None => (None, None, None, None),
    };
    let known_service = (kind == Some(1) || (kind.is_none() && known_file))
        && image
            .as_deref()
            .is_none_or(|path| known_path(path, &file, driver))
        && display
            .as_deref()
            .is_none_or(|name| name.eq_ignore_ascii_case(driver.display))
        && (known_file || display.is_some());
    let filters = class_key(driver, KEY_QUERY_VALUE)?.words("UpperFilters", RRF_RT_REG_MULTI_SZ)?;
    let filter = filters
        .iter()
        .any(|entry| entry.eq_ignore_ascii_case(driver.name));
    let blocked = (hash.is_some() && !known_file) || (service.is_some() && !known_service);
    let detail =
        format!(
        "{}.sys SHA-256={}；服务键={}，ImagePath={}，DisplayName={}，Type={:?}，Start={:?}；UpperFilters={:?}",
        driver.name, hash.as_deref().unwrap_or("缺失"), service.is_some(),
        image.as_deref().unwrap_or("未设置"), display.as_deref().unwrap_or("未设置"), kind, start, filters
    );
    let side = DriverSide {
        file: hash.is_some(),
        service: service.is_some(),
        filter,
        service_ready: service_ready(kind, start),
    };
    Ok((side, blocked, detail))
}

fn runtime_links() -> io::Result<Vec<u8>> {
    let mut present = Vec::new();
    let mut target = [0; 1024];
    for slot in 0..20 {
        // SAFETY: 设备名以 NUL 终止，目标缓冲区可写。
        let result = unsafe {
            QueryDosDeviceW(
                wide(format!("interception{slot:02}")).as_ptr(),
                target.as_mut_ptr(),
                target.len() as u32,
            )
        };
        if result != 0 {
            present.push(slot);
        } else {
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::NotFound {
                return Err(error);
            }
        }
    }
    Ok(present)
}

fn pending_files(directory: &Path) -> io::Result<bool> {
    let Some(key) = Key::open(SESSION_MANAGER, KEY_QUERY_VALUE)? else {
        return Ok(false);
    };
    for name in [
        "PendingFileRenameOperations",
        "PendingFileRenameOperations2",
    ] {
        for path in key.words(name, RRF_RT_REG_MULTI_SZ)? {
            if DRIVERS.iter().any(|driver| {
                known_path(
                    pending_file_path(&path),
                    &directory.join(format!("{}.sys", driver.name)),
                    driver,
                )
            }) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn restart_phase(directory: &Path) -> io::Result<Option<Restart>> {
    if pending_files(directory)? {
        return Ok(Some(Restart::Cleanup));
    }
    match Key::open(BOOT_KEY, KEY_QUERY_VALUE)?
        .map(|key| key.string("Phase"))
        .transpose()?
        .flatten()
        .as_deref()
    {
        None => Ok(None),
        Some("install") => Ok(Some(Restart::Install)),
        Some("cleanup") => Ok(Some(Restart::Cleanup)),
        Some(_) => Err(io::Error::other("驱动维护重启状态无法识别")),
    }
}

fn scan_inner() -> io::Result<State> {
    let directory = system_drivers()?;
    let mut registered = [DriverSide::default(); 2];
    let mut blocked = false;
    let mut detail = String::new();
    for (index, driver) in DRIVERS.iter().enumerate() {
        use std::fmt::Write as _;
        match side(driver, &directory) {
            Ok((parts, ambiguous, description)) => {
                registered[index] = parts;
                blocked |= ambiguous;
                let _ = writeln!(detail, "{description}");
            }
            Err(error) => {
                blocked = true;
                let _ = writeln!(detail, "{} 检查失败：{error}", driver.name);
            }
        }
    }
    let links = runtime_links();
    let restart = restart_phase(&directory);
    let loaded = links.as_ref().is_ok_and(|links| !links.is_empty());
    blocked |= links.is_err() || restart.is_err();
    detail.push_str(&format!(
        "内核设备链接：{links:?}\n安装或清理待重启：{restart:?}"
    ));
    Ok(State {
        configuration: configuration(registered, blocked),
        restart: restart.ok().flatten(),
        loaded,
        detail,
    })
}

pub fn scan() -> State {
    scan_inner().unwrap_or_else(|error| State {
        configuration: Configuration::Blocked,
        restart: None,
        loaded: false,
        detail: format!("读取 Interception 系统状态失败：{error}"),
    })
}

fn mark_restart(phase: &str) -> io::Result<()> {
    Key::create(MACHINE_KEY, false)?;
    Key::create(BOOT_KEY, true)?.write("Phase", REG_SZ, &wide(phase))
}

fn remove_filters(driver: &Driver) -> io::Result<()> {
    let key = class_key(driver, KEY_QUERY_VALUE | KEY_SET_VALUE)?;
    let mut filters = key.words("UpperFilters", RRF_RT_REG_MULTI_SZ)?;
    let before = filters.len();
    filters.retain(|entry| !entry.eq_ignore_ascii_case(driver.name));
    if filters.len() == before {
        return Ok(());
    }
    let mut value: Vec<_> = filters.iter().flat_map(wide).collect();
    if value.is_empty() {
        value.push(0);
    }
    value.push(0);
    key.write("UpperFilters", REG_MULTI_SZ, &value)
}

fn remove_driver_file(driver: &Driver, directory: &Path) -> io::Result<bool> {
    let file = directory.join(format!("{}.sys", driver.name));
    match fs::remove_file(&file) {
        Ok(()) => Ok(false),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) if matches!(e.raw_os_error(), Some(code) if code as u32 == ERROR_SHARING_VIOLATION || code as u32 == ERROR_ACCESS_DENIED) =>
        {
            // SAFETY: 文件已在固定系统目录校验，空目标表示在 Windows 重启后删除。
            let ok = unsafe {
                MoveFileExW(
                    wide(&file).as_ptr(),
                    ptr::null(),
                    MOVEFILE_DELAY_UNTIL_REBOOT,
                )
            };
            if ok != 0 {
                Ok(true)
            } else {
                Err(io::Error::last_os_error())
            }
        }
        Err(e) => Err(e),
    }
}

fn cleanup() -> Result<bool, String> {
    let directory = system_drivers().map_err(|e| e.to_string())?;
    for driver in &DRIVERS {
        remove_filters(driver).map_err(|e| format!("清除 {} 类过滤器失败：{e}", driver.name))?;
    }
    let mut scheduled = false;
    for driver in &DRIVERS {
        delete_key(&service_path(driver))
            .map_err(|e| format!("清除 {} 服务键失败：{e}", driver.name))?;
        scheduled |= remove_driver_file(driver, &directory)
            .map_err(|e| format!("清除 {}.sys 失败：{e}", driver.name))?;
    }
    let after = scan();
    if after.configuration == Configuration::Blocked {
        return Err(format!("清理后无法核验驱动状态。\n{}", after.detail));
    }
    let pending = pending_files(&directory).map_err(|e| format!("核对重启删除队列失败：{e}"))?;
    if after.loaded || pending || scheduled {
        mark_restart("cleanup").map_err(|e| format!("无法登记驱动维护状态：{e}"))?;
        return Ok(false);
    }
    if after.configuration != Configuration::Clean {
        return Err(format!("清理后仍有 Interception 残留。\n{}", after.detail));
    }
    Ok(true)
}

#[derive(Serialize, Deserialize)]
struct Report {
    id: String,
    result: Result<Outcome, String>,
    output: String,
    state_before: String,
    before_install: Option<String>,
    state_after: String,
}

fn perform(
    operation: Operation,
    output: &mut String,
    before_install: &mut Option<String>,
) -> Result<Outcome, String> {
    let state = scan();
    if state.configuration == Configuration::Blocked {
        return Err(format!(
            "驱动证据存在冲突或无法读取，请查看诊断详情。\n{}",
            state.detail
        ));
    }
    match state.restart {
        Some(Restart::Cleanup) => return Ok(Outcome::CleanupPendingReboot),
        Some(Restart::Install) => return Err("驱动已安装，请先重启 Windows。".into()),
        None => {}
    }
    if operation == Operation::Install && state.configuration == Configuration::Complete {
        return Err("已检测到完整的 Interception 安装。请在诊断修复查看通道状态。".into());
    }

    let installer = if operation == Operation::Install {
        let path = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name("resources")
            .join("install-interception.exe");
        let path =
            strip_verbatim(fs::canonicalize(path).map_err(|e| format!("找不到驱动安装程序：{e}"))?);
        let lock = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&path)
            .map_err(|e| format!("无法读入安装器：{e}"))?;
        if resource_integrity::sha256_file_hex(&path).map_err(|e| e.to_string())?
            != INSTALLER_SHA256
        {
            return Err("驱动安装程序完整性校验失败。".into());
        }
        Some((path, lock))
    } else {
        None
    };

    if state.configuration != Configuration::Clean && !cleanup()? {
        return Ok(Outcome::CleanupPendingReboot);
    }
    let after = scan();
    if !can_install_now(&after) {
        if after.configuration == Configuration::Clean && after.loaded {
            mark_restart("cleanup").map_err(|e| e.to_string())?;
            return Ok(Outcome::CleanupPendingReboot);
        }
        return Err(format!("安装前复查未通过。\n{}", after.detail));
    }
    let Some((path, _lock)) = installer else {
        return Ok(Outcome::Cleaned);
    };
    *before_install = Some(after.detail);
    let result = Command::new(&path)
        .arg("/install")
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("无法启动 Interception 安装器：{e}"))?;
    *output = format!(
        "{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    )
    .chars()
    .take(4096)
    .collect::<String>()
    .trim()
    .to_owned();
    if !result.status.success() {
        return Err(format!(
            "Interception 安装器返回错误码 {}。\n{output}",
            result.status.code().unwrap_or(-1)
        ));
    }
    if scan().configuration != Configuration::Complete {
        return Err("安装器已退出，复查发现驱动注册或过滤器不完整。请查看诊断。".into());
    }
    mark_restart("install").map_err(|e| format!("安装已完成，登记重启状态失败：{e}"))?;
    Ok(Outcome::Installed)
}

struct MaintenanceLock(HANDLE);

impl MaintenanceLock {
    fn acquire() -> Option<Self> {
        // SAFETY: 名称以 NUL 终止，默认安全描述符由 Windows 分配。
        let mutex = unsafe {
            CreateMutexW(
                ptr::null(),
                0,
                wide(r"Global\FlairBloom.InterceptionMaintenance").as_ptr(),
            )
        };
        if mutex.is_null() {
            return None;
        }
        // SAFETY: mutex 是已打开的互斥锁句柄。
        if matches!(
            unsafe { WaitForSingleObject(mutex, 0) },
            WAIT_OBJECT_0 | WAIT_ABANDONED
        ) {
            Some(Self(mutex))
        } else {
            // SAFETY: 超时未获得所有权，仍需关闭句柄。
            unsafe { CloseHandle(mutex) };
            None
        }
    }
}

impl Drop for MaintenanceLock {
    fn drop(&mut self) {
        // SAFETY: 此线程持有互斥锁，释放后关闭句柄。
        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}

pub fn child() -> Option<i32> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("--interception-maintenance") {
        return None;
    }
    let operation = match args.next().as_deref() {
        Some("install") => Operation::Install,
        Some("uninstall") => Operation::Uninstall,
        _ => return Some(2),
    };
    let Some(id) = args
        .next()
        .filter(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))
    else {
        return Some(2);
    };
    if args.next().is_some() || !is_process_elevated() {
        return Some(2);
    }
    let Some(_lock) = MaintenanceLock::acquire() else {
        return Some(3);
    };
    let key = match Key::create(MACHINE_KEY, false) {
        Ok(key) => key,
        Err(_) => return Some(4),
    };
    let state_before = scan().detail;
    let mut output = String::new();
    let mut before_install = None;
    let result = perform(operation, &mut output, &mut before_install);
    let report = Report {
        id,
        result,
        output,
        state_before,
        before_install,
        state_after: scan().detail,
    };
    let saved = serde_json::to_string(&report)
        .is_ok_and(|report| key.write("LastResult", REG_SZ, &wide(report)).is_ok());
    Some(if saved { 0 } else { 4 })
}

fn last_report() -> Option<Report> {
    let key = Key::open(MACHINE_KEY, KEY_QUERY_VALUE).ok()??;
    serde_json::from_str(&key.string("LastResult").ok()??).ok()
}

pub fn last_maintenance() -> Option<String> {
    let report = last_report()?;
    Some(format!(
        "结果：{:?}\n安装器输出：{}\n操作前：\n{}\n安装前复查：\n{}\n操作后：\n{}",
        report.result,
        report.output,
        report.state_before,
        report
            .before_install
            .as_deref()
            .unwrap_or("尚未进入安装阶段"),
        report.state_after
    ))
}

pub async fn maintain(operation: Operation, id: &str) -> Result<Outcome, String> {
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("无效的驱动维护请求。".into());
    }
    let executable = std::env::current_exe().map_err(|e| e.to_string())?;
    let action = match operation {
        Operation::Install => "install",
        Operation::Uninstall => "uninstall",
    };
    let params = format!("--interception-maintenance {action} {id}");
    match run_elevated_exe_capture(executable, Some(&params)).await? {
        0 => {
            last_report()
                .filter(|report| report.id == id)
                .ok_or_else(|| "无法读取本次驱动维护结果，请重新诊断。".to_string())?
                .result
        }
        3 => Err("另一个驱动维护操作正在执行。".into()),
        code => Err(format!("无法完成驱动维护（退出码 {code}）。")),
    }
}
