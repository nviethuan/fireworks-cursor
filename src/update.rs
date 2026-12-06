//! Kiểm tra bản mới trên GitHub Releases và tự cập nhật.
//!
//! * Hỏi `releases/latest` bằng `curl` có sẵn của macOS, nên app không phải mang
//!   theo thư viện HTTP/TLS nào.
//! * So version với `CARGO_PKG_VERSION` — tag `v0.2.0` tương ứng `version = "0.2.0"`
//!   trong `Cargo.toml` (workflow release kiểm tra đúng cặp này).
//! * Tải asset `.zip` của đúng kiến trúc (arm64 / x64), thay bundle đang chạy rồi
//!   mở lại app. Nếu không ghi được vào thư mục chứa app thì mở trang tải.

use crate::nsstring;
use cocoa::appkit::NSApp;
use cocoa::base::{id, nil, YES};
use objc::{class, msg_send, sel, sel_impl};
use std::ffi::CStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Repo phát hành. Đổi lúc build nếu fork:
/// `FIREWORKS_REPO=owner/name cargo build --release`
fn repo() -> &'static str {
    option_env!("FIREWORKS_REPO").unwrap_or("nviethuan/fireworks-cursor")
}

/// Tự kiểm tra bản mới khi mở app (mặc định bật).
const AUTO_CHECK_KEY: &str = "AutoUpdateCheck";
/// Lần kiểm tra gần nhất (giây kể từ 1970), để không gọi API quá dày.
const LAST_CHECK_KEY: &str = "LastUpdateCheck";
/// Khoảng cách giữa hai lần tự kiểm tra.
const CHECK_INTERVAL_SECS: f64 = 12.0 * 3600.0;

static SETTINGS_WINDOW: OnceLock<usize> = OnceLock::new();

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Hậu tố kiến trúc trong tên file release (khớp `package.sh`).
fn arch_slug() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x64"
    }
}

// ---------- Tuỳ chọn lưu trong NSUserDefaults ----------

fn defaults() -> id {
    unsafe { msg_send![class!(NSUserDefaults), standardUserDefaults] }
}

pub fn auto_check_enabled() -> bool {
    unsafe {
        let key = nsstring(AUTO_CHECK_KEY);
        let stored: id = msg_send![defaults(), objectForKey: key];
        if stored == nil {
            // Chưa từng đặt: bật
            return true;
        }
        msg_send![defaults(), boolForKey: key]
    }
}

pub fn set_auto_check(enabled: bool) {
    unsafe {
        let key = nsstring(AUTO_CHECK_KEY);
        let _: () = msg_send![defaults(), setBool: enabled forKey: key];
    }
}

fn last_check() -> f64 {
    unsafe {
        let key = nsstring(LAST_CHECK_KEY);
        let stored: id = msg_send![defaults(), objectForKey: key];
        if stored == nil {
            return 0.0;
        }
        msg_send![defaults(), doubleForKey: key]
    }
}

fn store_last_check(at: f64) {
    unsafe {
        let key = nsstring(LAST_CHECK_KEY);
        let _: () = msg_send![defaults(), setDouble: at forKey: key];
    }
}

fn unix_now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Gọi từ `main` sau khi dựng panel settings, để alert hiện dạng sheet trên đó.
pub fn set_settings_window(window: usize) {
    let _ = SETTINGS_WINDOW.set(window);
}

// ---------- Version ----------

/// "1.2.3" -> [1, 2, 3]; "v1.2.3-beta.1" -> [1, 2, 3, 1]
fn version_parts(version: &str) -> Vec<u64> {
    version
        .split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse().ok())
        .take(4)
        .collect()
}

fn is_newer(candidate: &str, current: &str) -> bool {
    let candidate = version_parts(candidate);
    if candidate.is_empty() {
        return false;
    }
    let current = version_parts(current);
    for index in 0..candidate.len().max(current.len()) {
        let a = candidate.get(index).copied().unwrap_or(0);
        let b = current.get(index).copied().unwrap_or(0);
        if a != b {
            return a > b;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{is_newer, parse_release, version_parts};

    #[test]
    fn compares_versions() {
        assert!(is_newer("0.2.0", "0.1.0"));
        assert!(is_newer("v0.1.10", "0.1.9"));
        assert!(is_newer("1.0", "0.9.9"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.2.0"));
        assert_eq!(version_parts("v1.2.3-beta.1"), vec![1, 2, 3, 1]);
    }

    #[test]
    fn parses_release_json() {
        let json = r#"{
          "html_url": "https://github.com/nviethuan/fireworks-cursor/releases/tag/v0.2.0",
          "tag_name": "v0.2.0",
          "body": "- Thêm sóng nước\n- Sửa lỗi \"tap\" bị tắt",
          "assets": [
            {"name": "a.dmg", "browser_download_url": "https://x/MacFireworks-0.2.0-arm64.dmg"},
            {"name": "b.zip", "browser_download_url": "https://x/MacFireworks-0.2.0-arm64.zip"},
            {"name": "c.dmg", "browser_download_url": "https://x/MacFireworks-0.2.0-x64.dmg"},
            {"name": "d.zip", "browser_download_url": "https://x/MacFireworks-0.2.0-x64.zip"}
          ]
        }"#;
        let release = parse_release(json).expect("parse được release");
        assert_eq!(release.version, "0.2.0");
        assert!(release.notes.contains("Thêm sóng nước"));
        assert!(release.page_url.ends_with("v0.2.0"));
        let arch = super::arch_slug();
        assert!(release.zip_url.unwrap().ends_with(&format!("-{arch}.zip")));
        assert!(release.dmg_url.unwrap().ends_with(&format!("-{arch}.dmg")));
    }

    #[test]
    fn ignores_assets_of_other_architectures() {
        // Chỉ có asset của kiến trúc khác: không được lấy đại file đó.
        let other_arch = if super::arch_slug() == "arm64" { "x64" } else { "arm64" };
        let json = format!(
            r#"{{
              "tag_name": "v0.9.0",
              "html_url": "https://github.com/x/y/releases/tag/v0.9.0",
              "assets": [
                {{"browser_download_url": "https://x/MacFireworks-0.9.0-{other_arch}.dmg"}},
                {{"browser_download_url": "https://x/MacFireworks-0.9.0-{other_arch}.zip"}}
              ]
            }}"#
        );
        let release = parse_release(&json).expect("parse được release");
        assert!(release.zip_url.is_none());
        assert!(release.dmg_url.is_none());
    }
}

// ---------- Release trên GitHub ----------

struct Release {
    version: String,
    page_url: String,
    notes: String,
    zip_url: Option<String>,
    dmg_url: Option<String>,
}

enum CheckResult {
    UpToDate,
    Available(Release),
    Failed(String),
}

fn run_curl(args: &[&str]) -> Result<Vec<u8>, String> {
    let output = Command::new("/usr/bin/curl")
        .args(args)
        .output()
        .map_err(|err| format!("Không chạy được curl: {err}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("curl lỗi: {}", stderr.trim()));
    }
    Ok(output.stdout)
}

fn fetch_latest() -> Result<Release, String> {
    let url = format!("https://api.github.com/repos/{}/releases/latest", repo());
    let user_agent = format!("User-Agent: MacFireworks/{}", current_version());
    let body = run_curl(&[
        "-fsSL",
        "--max-time",
        "20",
        "-H",
        "Accept: application/vnd.github+json",
        "-H",
        &user_agent,
        &url,
    ])?;
    parse_release(&String::from_utf8_lossy(&body))
}

/// Đọc giá trị chuỗi của `"key"` trong JSON (đủ dùng cho response của GitHub).
fn json_string(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\":");
    let start = json.find(&needle)? + needle.len();
    let rest = json[start..].trim_start();
    let rest = rest.strip_prefix('"')?;

    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => {}
                Some('u') => {
                    // \uXXXX: bỏ escape, giữ một khoảng trắng để chữ không dính nhau
                    for _ in 0..4 {
                        chars.next();
                    }
                    out.push(' ');
                }
                Some(other) => out.push(other),
                None => break,
            },
            other => out.push(other),
        }
    }
    None
}

/// Mọi giá trị chuỗi của `"key"` (dùng cho danh sách asset).
fn json_strings(json: &str, key: &str) -> Vec<String> {
    let needle = format!("\"{key}\":");
    let mut out = Vec::new();
    let mut offset = 0;
    while let Some(position) = json[offset..].find(&needle) {
        let start = offset + position;
        if let Some(value) = json_string(&json[start..], key) {
            out.push(value);
        }
        offset = start + needle.len();
    }
    out
}

fn parse_release(json: &str) -> Result<Release, String> {
    let tag = json_string(json, "tag_name").ok_or("Release không có tag_name")?;
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    let page_url = json_string(json, "html_url").unwrap_or_default();
    let notes = json_string(json, "body").unwrap_or_default();
    let urls = json_strings(json, "browser_download_url");

    // Chỉ nhận asset đúng kiến trúc của máy đang chạy: cài nhầm bản Intel trên
    // Apple Silicon (hoặc ngược lại) sẽ làm app không mở được, nên thà thiếu URL
    // để phần cài đặt báo lỗi rõ ràng cho người dùng.
    let arch = arch_slug();
    let arch_zip = format!("-{arch}.zip");
    let arch_dmg = format!("-{arch}.dmg");
    let zip_url = urls.iter().find(|url| url.ends_with(&arch_zip)).cloned();
    let dmg_url = urls.iter().find(|url| url.ends_with(&arch_dmg)).cloned();

    Ok(Release {
        version,
        page_url,
        notes,
        zip_url,
        dmg_url,
    })
}

fn check() -> CheckResult {
    match fetch_latest() {
        Ok(release) => {
            if is_newer(&release.version, current_version()) {
                CheckResult::Available(release)
            } else {
                CheckResult::UpToDate
            }
        }
        Err(err) => CheckResult::Failed(err),
    }
}

// ---------- UI (phải chạy trên main thread) ----------

/// Đẩy closure sang main queue: AppKit không được gọi từ thread mạng.
///
/// Block của `block` crate chỉ nhận closure `Fn`, nên closure một-lần được giữ
/// trong `Cell` để lấy ra đúng một lần.
fn on_main(work: Box<dyn FnOnce()>) {
    unsafe {
        let slot = std::cell::Cell::new(Some(work));
        let handler = block::ConcreteBlock::new(move || {
            if let Some(callback) = slot.take() {
                callback();
            }
        })
        .copy();
        let queue: id = msg_send![class!(NSOperationQueue), mainQueue];
        let _: () = msg_send![queue, addOperationWithBlock: &*handler];
    }
}

unsafe fn build_alert(message: &str, info: &str, buttons: &[&str]) -> id {
    let alert: id = msg_send![class!(NSAlert), alloc];
    let alert: id = msg_send![alert, init];
    let _: () = msg_send![alert, setMessageText: nsstring(message)];
    let _: () = msg_send![alert, setInformativeText: nsstring(info)];
    // NSAlertStyleInformational
    let _: () = msg_send![alert, setAlertStyle: 1i64];
    for title in buttons {
        let _: id = msg_send![alert, addButtonWithTitle: nsstring(title)];
    }
    alert
}

/// Hiện alert dạng sheet trên panel settings (tự mở panel nếu đang đóng).
fn show_alert(alert: id, then: Box<dyn FnOnce(i64)>) {
    unsafe {
        if let Some(window) = SETTINGS_WINDOW.get() {
            let window = *window as id;
            let _: () = msg_send![NSApp(), activateIgnoringOtherApps: YES];
            let _: () = msg_send![window, makeKeyAndOrderFront: nil];
            let slot = std::cell::Cell::new(Some(then));
            let handler = block::ConcreteBlock::new(move |response: i64| {
                if let Some(callback) = slot.take() {
                    callback(response);
                }
            })
            .copy();
            let _: () =
                msg_send![alert, beginSheetModalForWindow: window completionHandler: &*handler];
        } else {
            let response: i64 = msg_send![alert, runModal];
            then(response);
        }
    }
}

fn open_url(url: &str) {
    if url.is_empty() {
        return;
    }
    let _ = Command::new("/usr/bin/open").arg(url).status();
}

fn notes_snippet(notes: &str) -> String {
    let notes = notes.trim();
    if notes.is_empty() {
        return String::new();
    }
    let mut snippet: String = notes.chars().take(600).collect();
    if notes.chars().count() > 600 {
        snippet.push('…');
    }
    format!("\n\n{snippet}")
}

fn present_available(release: Release) {
    let message = format!("Đã có Mac Fireworks {}", release.version);
    let info = format!(
        "Bạn đang dùng bản {}.{}",
        current_version(),
        notes_snippet(&release.notes)
    );
    unsafe {
        let alert = build_alert(&message, &info, &["Cập nhật ngay", "Để sau"]);
        let handle = alert as usize;
        show_alert(
            alert,
            Box::new(move |response| {
                // NSAlertFirstButtonReturn
                if response == 1000 {
                    install_async(release);
                } else {
                    let _: () = msg_send![handle as id, release];
                }
            }),
        );
    }
}

fn present_up_to_date() {
    let message = format!("Bạn đang dùng bản mới nhất ({})", current_version());
    unsafe {
        let alert = build_alert(&message, "Không có bản cập nhật nào.", &["OK"]);
        let handle = alert as usize;
        show_alert(
            alert,
            Box::new(move |_| {
                let _: () = msg_send![handle as id, release];
            }),
        );
    }
}

fn present_error(error: String, page_url: String) {
    unsafe {
        let alert = build_alert(
            "Không kiểm tra được bản mới",
            &error,
            &["Đóng", "Mở trang tải"],
        );
        let handle = alert as usize;
        show_alert(
            alert,
            Box::new(move |response| {
                if response == 1001 {
                    open_url(&page_url);
                }
                let _: () = msg_send![handle as id, release];
            }),
        );
    }
}

fn present_install_error(error: String, fallback_url: String) {
    unsafe {
        let alert = build_alert(
            "Không tự cập nhật được",
            &format!("{error}\n\nBạn có thể tải và cài bản mới bằng tay."),
            &["Đóng", "Mở trang tải"],
        );
        let handle = alert as usize;
        show_alert(
            alert,
            Box::new(move |response| {
                if response == 1001 {
                    open_url(&fallback_url);
                }
                let _: () = msg_send![handle as id, release];
            }),
        );
    }
}

// ---------- Cài đặt bản mới ----------

fn run_tool(command: &str, args: &[String]) -> Result<(), String> {
    let output = Command::new(command)
        .args(args)
        .output()
        .map_err(|err| format!("Không chạy được {command}: {err}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("{command} lỗi: {}", stderr.trim()));
    }
    Ok(())
}

/// Đường dẫn bundle `.app` đang chạy, `None` nếu chạy binary trần (cargo run).
fn current_bundle() -> Option<PathBuf> {
    unsafe {
        let bundle: id = msg_send![class!(NSBundle), mainBundle];
        if bundle == nil {
            return None;
        }
        let path: id = msg_send![bundle, bundlePath];
        if path == nil {
            return None;
        }
        let raw: *const std::os::raw::c_char = msg_send![path, UTF8String];
        if raw.is_null() {
            return None;
        }
        let path = PathBuf::from(CStr::from_ptr(raw).to_string_lossy().to_string());
        if path.extension().map(|ext| ext == "app").unwrap_or(false) {
            Some(path)
        } else {
            None
        }
    }
}

fn download(url: &str, to: &Path) -> Result<(), String> {
    let target = to.to_string_lossy().to_string();
    run_curl(&["-fsSL", "--max-time", "300", "-o", &target, url])?;
    if !to.exists() {
        return Err("File tải về không tồn tại".to_string());
    }
    Ok(())
}

fn find_app(dir: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().map(|ext| ext == "app").unwrap_or(false) {
            return Some(path);
        }
    }
    None
}

/// Danh tính ký của một bundle (dòng `Authority=` đầu tiên là chứng chỉ lá),
/// `None` nếu bundle ký ad-hoc.
fn signing_identity(app: &Path) -> Option<String> {
    let output = Command::new("/usr/bin/codesign")
        .args(["-dv", "--verbose=4"])
        .arg(app)
        .output()
        .ok()?;
    // `codesign -dv` ghi phần chẩn đoán ra stderr
    let text = String::from_utf8_lossy(&output.stderr);
    text.lines()
        .filter_map(|line| line.strip_prefix("Authority="))
        .map(|line| line.trim().to_string())
        .find(|line| {
            line.starts_with("Apple Development: ") || line.starts_with("Developer ID Application: ")
        })
}

/// Danh tính ký có sẵn trong keychain — chọn giống `package.sh`.
fn local_identity() -> Option<String> {
    let output = Command::new("/usr/bin/security")
        .args(["find-identity", "-v", "-p", "codesigning"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let pick = |prefix: &str| {
        text.lines()
            .filter_map(|line| line.split('"').nth(1))
            .find(|name| name.starts_with(prefix))
            .map(|name| name.to_string())
    };
    pick("Apple Development: ").or_else(|| pick("Developer ID Application: "))
}

/// macOS nhớ quyền Accessibility / Input Monitoring theo *yêu cầu chữ ký* của app,
/// không theo đường dẫn. Bản phát hành từ CI ký ad-hoc (runner không có chứng chỉ),
/// nên cập nhật xong là quyền cũ hết khớp: không tạo được event tap và cả hiệu ứng
/// click lẫn tiếng click tắt ngóm. Ký lại bản mới bằng đúng danh tính của bản đang
/// chạy (hoặc danh tính có sẵn trên máy) để quyền đã cấp vẫn dùng được.
fn resign_staged(staged: &Path, current: &Path) -> Result<(), String> {
    let Some(identity) = signing_identity(current).or_else(local_identity) else {
        // Máy không có chứng chỉ: bản mới vẫn ad-hoc, người dùng sẽ phải cấp lại quyền.
        return Ok(());
    };

    let staged = staged.to_string_lossy().to_string();
    let mut args = vec!["--force".to_string()];
    // Bản phát hành (Developer ID) cần hardened runtime + timestamp như `package.sh`
    if identity.starts_with("Developer ID Application: ") {
        args.push("--options".to_string());
        args.push("runtime".to_string());
        args.push("--timestamp".to_string());
    }
    args.push("--sign".to_string());
    args.push(identity);
    args.push(staged.clone());
    run_tool("/usr/bin/codesign", &args)?;
    run_tool(
        "/usr/bin/codesign",
        &["--verify".to_string(), "--strict".to_string(), staged],
    )
    .map_err(|err| format!("Chữ ký bản mới không hợp lệ: {err}"))?;
    Ok(())
}

/// Thay bundle đang chạy bằng bản mới, giữ bản cũ làm backup để lùi nếu lỗi.
fn replace_bundle(bundle: &Path, new_app: &Path) -> Result<(), String> {
    let parent = bundle
        .parent()
        .ok_or("Không xác định được thư mục chứa app")?;
    let staged = parent.join(".MacFireworks.update");
    let backup = parent.join(".MacFireworks.backup");

    let _ = fs::remove_dir_all(&staged);
    let _ = fs::remove_dir_all(&backup);

    run_tool(
        "/usr/bin/ditto",
        &[
            new_app.to_string_lossy().to_string(),
            staged.to_string_lossy().to_string(),
        ],
    )?;

    // File tải từ mạng có thể mang cờ quarantine; curl thì không nhưng cứ dọn cho chắc.
    let _ = Command::new("/usr/bin/xattr")
        .args(["-dr", "com.apple.quarantine"])
        .arg(&staged)
        .status();

    // Ký lại trước khi thay: xem `resign_staged`
    resign_staged(&staged, bundle)?;

    fs::rename(bundle, &backup).map_err(|err| format!("Không thay được app đang chạy: {err}"))?;
    if let Err(err) = fs::rename(&staged, bundle) {
        let _ = fs::rename(&backup, bundle);
        return Err(format!("Không cài được bản mới: {err}"));
    }
    let _ = fs::remove_dir_all(&backup);
    Ok(())
}

fn install(release: &Release) -> Result<PathBuf, String> {
    let zip_url = release.zip_url.clone().ok_or_else(|| {
        format!(
            "Bản {} không có file cập nhật cho kiến trúc {} (cần file tên …-{}.zip). Hãy tải file .dmg và cài bằng tay.",
            release.version,
            arch_slug(),
            arch_slug()
        )
    })?;
    let bundle = current_bundle()
        .ok_or("App đang chạy ngoài bundle .app nên không tự thay được — hãy cài bằng file .dmg")?;

    let workdir = std::env::temp_dir().join(format!("macfireworks-update-{}", std::process::id()));
    let _ = fs::remove_dir_all(&workdir);
    fs::create_dir_all(&workdir).map_err(|err| format!("Không tạo được thư mục tạm: {err}"))?;

    let archive = workdir.join("update.zip");
    download(&zip_url, &archive)?;

    let extract = workdir.join("extract");
    run_tool(
        "/usr/bin/ditto",
        &[
            "-x".to_string(),
            "-k".to_string(),
            archive.to_string_lossy().to_string(),
            extract.to_string_lossy().to_string(),
        ],
    )?;

    let new_app = find_app(&extract).ok_or("File tải về không chứa MacFireworks.app")?;
    replace_bundle(&bundle, &new_app)?;
    let _ = fs::remove_dir_all(&workdir);
    Ok(bundle)
}

fn relaunch(bundle: &Path) {
    let _ = Command::new("/usr/bin/open")
        .arg("-n")
        .arg(bundle)
        .status();
    unsafe {
        let _: () = msg_send![NSApp(), terminate: nil];
    }
}

fn install_async(release: Release) {
    let fallback = release
        .dmg_url
        .clone()
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| release.page_url.clone());
    thread::spawn(move || {
        let result = install(&release);
        on_main(Box::new(move || match result {
            Ok(bundle) => relaunch(&bundle),
            Err(error) => present_install_error(error, fallback),
        }));
    });
}

// ---------- Điểm vào ----------

/// Người dùng bấm "Check for updates".
pub fn manual_check() {
    store_last_check(unix_now());
    thread::spawn(|| {
        let result = check();
        on_main(Box::new(move || match result {
            CheckResult::UpToDate => present_up_to_date(),
            CheckResult::Available(release) => present_available(release),
            CheckResult::Failed(error) => {
                present_error(error, format!("https://github.com/{}/releases", repo()))
            }
        }));
    });
}

/// Tự kiểm tra sau khi mở app (chờ vài giây cho UI ổn định) và mỗi giờ một lần —
/// chỉ thật sự gọi API khi đã quá 12 giờ kể từ lần trước.
pub fn spawn_auto_check() {
    thread::spawn(|| {
        thread::sleep(Duration::from_secs(8));
        let mut announced = String::new();
        loop {
            if auto_check_enabled() {
                let now = unix_now();
                if now - last_check() >= CHECK_INTERVAL_SECS {
                    store_last_check(now);
                    if let CheckResult::Available(release) = check() {
                        if release.version != announced {
                            announced = release.version.clone();
                            on_main(Box::new(move || present_available(release)));
                        }
                    }
                }
            }
            thread::sleep(Duration::from_secs(3600));
        }
    });
}

/// Dòng "Version x.y.z" trong panel settings.
pub fn version_label() -> String {
    format!("Version {}", current_version())
}
