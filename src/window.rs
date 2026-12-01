//! Foreground window detection, used for per-app profiles, the per-app
//! disable list and pausing in fullscreen games.
//!
//! * Windows: Win32 foreground window + process image path.
//! * macOS: `NSWorkspace` frontmost application.
//! * Linux: Hyprland IPC, Sway IPC (`swaymsg`), KDE (`kdotool`), X11 (`xprop`).
//!   GNOME on Wayland does not expose the focused window to other apps.

use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WindowInfo {
    /// Executable name without extension, lowercase (e.g. `firefox`).
    pub process: String,
    /// Wayland app id / X11 class / bundle name, if known.
    pub app_id: String,
    pub title: String,
    pub fullscreen: bool,
}

fn normalize(name: &str) -> String {
    let lower = name.trim().to_ascii_lowercase();
    lower.strip_suffix(".exe").unwrap_or(&lower).to_string()
}

impl WindowInfo {
    /// Does a profile/disable-list entry refer to this window?
    pub fn matches(&self, entry: &str) -> bool {
        let e = normalize(entry);
        !e.is_empty() && (e == self.process || e == normalize(&self.app_id))
    }

    pub fn display_name(&self) -> String {
        if !self.app_id.is_empty() && normalize(&self.app_id) != self.process {
            format!("{} ({})", self.process, self.app_id)
        } else {
            self.process.clone()
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct WindowState {
    pub current: Option<WindowInfo>,
    /// Name of the detection method, or `None` when unsupported here.
    pub backend: Option<&'static str>,
    pub recent: Vec<String>,
}

pub type SharedWindow = Arc<Mutex<WindowState>>;

/// Spawn the polling thread.
pub fn spawn_watcher() -> SharedWindow {
    let shared: SharedWindow = Arc::new(Mutex::new(WindowState::default()));
    let s = shared.clone();
    std::thread::Builder::new()
        .name("window-watcher".into())
        .spawn(move || {
            let mut detector = Detector::new();
            s.lock().backend = detector.backend();
            loop {
                let info = detector.poll();
                {
                    let mut st = s.lock();
                    if let Some(w) = &info
                        && !w.process.is_empty()
                        && st.recent.first() != Some(&w.process)
                    {
                        let p = w.process.clone();
                        st.recent.retain(|r| *r != p);
                        st.recent.insert(0, p);
                        st.recent.truncate(25);
                    }
                    st.current = info;
                    st.backend = detector.backend();
                }
                std::thread::sleep(Duration::from_millis(350));
            }
        })
        .expect("spawn window watcher");
    shared
}

// ---------------------------------------------------------------------------

#[cfg(target_os = "linux")]
mod imp {
    use super::{WindowInfo, normalize};
    use std::io::{Read, Write};
    use std::os::unix::net::UnixStream;
    use std::process::Command;
    use std::time::Duration;

    #[derive(Clone, Copy, PartialEq)]
    enum Kind {
        Hyprland,
        Sway,
        Kde,
        X11,
        None,
    }

    pub struct Detector {
        kind: Kind,
    }

    fn env(name: &str) -> Option<String> {
        std::env::var(name).ok().filter(|v| !v.is_empty())
    }

    fn have(cmd: &str) -> bool {
        Command::new("sh").arg("-c").arg(format!("command -v {cmd}")).output().map(|o| o.status.success()).unwrap_or(false)
    }

    fn process_name(pid: u64) -> Option<String> {
        if pid == 0 {
            return None;
        }
        if let Ok(exe) = std::fs::read_link(format!("/proc/{pid}/exe"))
            && let Some(stem) = exe.file_name().and_then(|s| s.to_str())
        {
            // Wine/Proton games: prefer the Windows executable name.
            if (stem.starts_with("wine") || stem.contains("preloader"))
                && let Ok(cmd) = std::fs::read(format!("/proc/{pid}/cmdline"))
                && let Some(first) = cmd.split(|b| *b == 0).next()
            {
                let s = String::from_utf8_lossy(first);
                if let Some(name) = s.rsplit(['\\', '/']).next() {
                    return Some(normalize(name));
                }
            }
            return Some(normalize(stem));
        }
        std::fs::read_to_string(format!("/proc/{pid}/comm")).ok().map(|s| normalize(&s))
    }

    impl Detector {
        pub fn new() -> Self {
            let wayland = env("WAYLAND_DISPLAY").is_some();
            let kind = if env("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
                Kind::Hyprland
            } else if env("SWAYSOCK").is_some() {
                Kind::Sway
            } else if wayland && env("XDG_CURRENT_DESKTOP").is_some_and(|d| d.contains("KDE")) && have("kdotool") {
                Kind::Kde
            } else if !wayland && env("DISPLAY").is_some() && have("xprop") {
                Kind::X11
            } else {
                Kind::None
            };
            Self { kind }
        }

        pub fn backend(&self) -> Option<&'static str> {
            match self.kind {
                Kind::Hyprland => Some("Hyprland IPC"),
                Kind::Sway => Some("Sway IPC"),
                Kind::Kde => Some("KWin (kdotool)"),
                Kind::X11 => Some("X11"),
                Kind::None => None,
            }
        }

        pub fn poll(&mut self) -> Option<WindowInfo> {
            match self.kind {
                Kind::Hyprland => hyprland(),
                Kind::Sway => sway(),
                Kind::Kde => kde(),
                Kind::X11 => x11(),
                Kind::None => None,
            }
        }
    }

    pub fn hyprland_socket() -> Option<std::path::PathBuf> {
        let sig = env("HYPRLAND_INSTANCE_SIGNATURE")?;
        let runtime = env("XDG_RUNTIME_DIR").unwrap_or_else(|| "/tmp".into());
        let p = std::path::PathBuf::from(runtime).join("hypr").join(&sig).join(".socket.sock");
        if p.exists() { Some(p) } else { Some(std::path::PathBuf::from("/tmp/hypr").join(sig).join(".socket.sock")) }
    }

    /// Send one request over the Hyprland command socket.
    pub fn hyprland_request(request: &str) -> Option<String> {
        let mut s = UnixStream::connect(hyprland_socket()?).ok()?;
        s.set_read_timeout(Some(Duration::from_millis(500))).ok()?;
        s.write_all(request.as_bytes()).ok()?;
        let mut out = String::new();
        s.read_to_string(&mut out).ok()?;
        Some(out)
    }

    fn hyprland() -> Option<WindowInfo> {
        let text = hyprland_request("j/activewindow")?;
        let v: serde_json::Value = serde_json::from_str(&text).ok()?;
        let pid = v.get("pid")?.as_i64().unwrap_or(0).max(0) as u64;
        let class = v.get("class").and_then(|c| c.as_str()).unwrap_or_default().to_string();
        let fullscreen = match v.get("fullscreen") {
            Some(serde_json::Value::Bool(b)) => *b,
            // 0 = none, 1 = maximized, 2 = fullscreen, 3 = both.
            Some(serde_json::Value::Number(n)) => n.as_i64().unwrap_or(0) >= 2,
            _ => false,
        };
        Some(WindowInfo {
            process: process_name(pid).unwrap_or_else(|| normalize(&class)),
            app_id: class,
            title: v.get("title").and_then(|t| t.as_str()).unwrap_or_default().to_string(),
            fullscreen,
        })
    }

    fn find_focused(node: &serde_json::Value) -> Option<&serde_json::Value> {
        if node.get("focused").and_then(|f| f.as_bool()) == Some(true) && node.get("pid").is_some() {
            return Some(node);
        }
        for key in ["nodes", "floating_nodes"] {
            if let Some(children) = node.get(key).and_then(|n| n.as_array()) {
                for c in children {
                    if let Some(f) = find_focused(c) {
                        return Some(f);
                    }
                }
            }
        }
        None
    }

    fn sway() -> Option<WindowInfo> {
        let out = Command::new("swaymsg").args(["-t", "get_tree", "-r"]).output().ok()?;
        let tree: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
        let n = find_focused(&tree)?;
        let pid = n.get("pid").and_then(|p| p.as_u64()).unwrap_or(0);
        let app_id = n
            .get("app_id")
            .and_then(|a| a.as_str())
            .or_else(|| n.pointer("/window_properties/class").and_then(|c| c.as_str()))
            .unwrap_or_default()
            .to_string();
        Some(WindowInfo {
            process: process_name(pid).unwrap_or_else(|| normalize(&app_id)),
            app_id,
            title: n.get("name").and_then(|t| t.as_str()).unwrap_or_default().to_string(),
            fullscreen: n.get("fullscreen_mode").and_then(|f| f.as_u64()).unwrap_or(0) > 0,
        })
    }

    fn run(cmd: &str, args: &[&str]) -> Option<String> {
        let out = Command::new(cmd).args(args).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    }

    fn kde() -> Option<WindowInfo> {
        let pid: u64 = run("kdotool", &["getactivewindow", "getwindowpid"])?.parse().ok()?;
        let title = run("kdotool", &["getactivewindow", "getwindowname"]).unwrap_or_default();
        let class = run("kdotool", &["getactivewindow", "getwindowclassname"]).unwrap_or_default();
        Some(WindowInfo { process: process_name(pid)?, app_id: class, title, fullscreen: false })
    }

    fn x11() -> Option<WindowInfo> {
        let root = run("xprop", &["-root", "_NET_ACTIVE_WINDOW"])?;
        let id = root.rsplit(' ').next()?.trim().to_string();
        if id == "0x0" {
            return None;
        }
        let props = run("xprop", &["-id", &id, "_NET_WM_PID", "_NET_WM_STATE", "WM_CLASS", "_NET_WM_NAME"])?;
        let mut info = WindowInfo::default();
        let mut pid = 0;
        for line in props.lines() {
            if let Some(v) = line.strip_prefix("_NET_WM_PID(CARDINAL) = ") {
                pid = v.trim().parse().unwrap_or(0);
            } else if line.starts_with("_NET_WM_STATE") {
                info.fullscreen = line.contains("_NET_WM_STATE_FULLSCREEN");
            } else if let Some(v) = line.strip_prefix("WM_CLASS(STRING) = ") {
                info.app_id = v.split(", ").last().unwrap_or("").trim_matches('"').to_string();
            } else if let Some(v) = line.strip_prefix("_NET_WM_NAME(UTF8_STRING) = ") {
                info.title = v.trim_matches('"').to_string();
            }
        }
        info.process = process_name(pid).unwrap_or_else(|| normalize(&info.app_id));
        Some(info)
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use super::{WindowInfo, normalize};
    use windows_sys::Win32::Foundation::{CloseHandle, RECT};
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, GetClassNameW, GetDesktopWindow, GetForegroundWindow, GetShellWindow, GetWindowLongW, GetWindowRect, GetWindowTextW,
        GetWindowThreadProcessId, WS_CAPTION,
    };

    /// Window classes of the desktop / shell. They cover the whole monitor but
    /// are not fullscreen apps.
    const SHELL_CLASSES: [&str; 4] = ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"];

    pub struct Detector;

    impl Detector {
        pub fn new() -> Self {
            Detector
        }

        pub fn backend(&self) -> Option<&'static str> {
            Some("Win32")
        }

        pub fn poll(&mut self) -> Option<WindowInfo> {
            unsafe {
                let hwnd = GetForegroundWindow();
                if hwnd.is_null() || hwnd == GetShellWindow() || hwnd == GetDesktopWindow() {
                    return None;
                }
                let mut pid = 0u32;
                GetWindowThreadProcessId(hwnd, &mut pid);
                let mut process = String::new();
                let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                if !handle.is_null() {
                    let mut buf = [0u16; 1024];
                    let mut len = buf.len() as u32;
                    if QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) != 0 {
                        let path = String::from_utf16_lossy(&buf[..len as usize]);
                        process = normalize(path.rsplit('\\').next().unwrap_or(&path));
                    }
                    CloseHandle(handle);
                }
                let mut title = [0u16; 512];
                let n = GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32);
                let title = String::from_utf16_lossy(&title[..n.max(0) as usize]);

                let mut class = [0u16; 256];
                let n = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
                let class = String::from_utf16_lossy(&class[..n.max(0) as usize]);
                // Maximized windows keep their title bar; fullscreen games and players don't.
                let has_caption = (GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_CAPTION) == WS_CAPTION;

                let mut rect: RECT = std::mem::zeroed();
                let mut fullscreen = false;
                if !has_caption && !SHELL_CLASSES.contains(&class.as_str()) && GetWindowRect(hwnd, &mut rect) != 0 {
                    let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                    let mut mi: MONITORINFO = std::mem::zeroed();
                    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
                    if GetMonitorInfoW(monitor, &mut mi) != 0 {
                        let m = mi.rcMonitor;
                        fullscreen = rect.left <= m.left && rect.top <= m.top && rect.right >= m.right && rect.bottom >= m.bottom;
                    }
                }
                Some(WindowInfo { process, app_id: String::new(), title, fullscreen })
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::{WindowInfo, normalize};

    pub struct Detector;

    impl Detector {
        pub fn new() -> Self {
            Detector
        }

        pub fn backend(&self) -> Option<&'static str> {
            Some("NSWorkspace")
        }

        pub fn poll(&mut self) -> Option<WindowInfo> {
            use objc2_app_kit::NSWorkspace;
            let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
            let name = app.localizedName().map(|s| s.to_string()).unwrap_or_default();
            let bundle = app.bundleIdentifier().map(|s| s.to_string()).unwrap_or_default();
            let exe = app.executableURL().and_then(|u| u.lastPathComponent()).map(|s| s.to_string()).unwrap_or_else(|| name.clone());
            Some(WindowInfo {
                process: normalize(&exe),
                app_id: if bundle.is_empty() { name.clone() } else { bundle },
                title: name,
                fullscreen: false,
            })
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
mod imp {
    use super::WindowInfo;
    pub struct Detector;
    impl Detector {
        pub fn new() -> Self {
            Detector
        }
        pub fn backend(&self) -> Option<&'static str> {
            None
        }
        pub fn poll(&mut self) -> Option<WindowInfo> {
            None
        }
    }
}

use imp::Detector;
#[cfg(target_os = "linux")]
pub use imp::hyprland_request;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_ignores_case_and_exe() {
        let w = WindowInfo { process: "game".into(), app_id: "com.example.Game".into(), ..Default::default() };
        assert!(w.matches("Game.exe"));
        assert!(w.matches("GAME"));
        assert!(w.matches("com.example.game"));
        assert!(!w.matches("other"));
    }
}
