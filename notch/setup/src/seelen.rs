//! Finding, installing, closing and starting Seelen UI.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use windows::Foundation::Uri;
use windows::Management::Deployment::{AddPackageOptions, PackageManager};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
use windows::Win32::System::Com::Urlmon::URLDownloadToFileW;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
use windows::Win32::UI::Shell::{
    AO_NONE, ApplicationActivationManager, IApplicationActivationManager, SEE_MASK_NOASYNC,
    SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
use windows::core::{HSTRING, PCWSTR, w};
use windows_registry::{CURRENT_USER, LOCAL_MACHINE};

/// The one the notch was tested with. Seelen updates itself later.
/// shortcut: the x64 package, which Windows on ARM runs in emulation. Add the arm64 one if somebody
/// needs it.
pub const VERSION: &str = "2.9.0";
const ADDRESS: &str =
    "https://github.com/eythaann/Seelen-UI/releases/download/v2.9.0/Seelen.UI_2.9.0.0_x64.Msix";
const SHA256: &str = "409a0578041c418cd14a27fe012da504b16c34a98f0ecaad22b908de83183bf9";
const FAMILY: &str = "Seelen.SeelenUI_p6yyn03m1894e";
/// Seelen UI and its service.
const ITS: [&str; 2] = ["seelen-ui.exe", "slu-service.exe"];

const NO_WINDOW: u32 = 0x0800_0000;

/// The Store package, or the folder of the classic installer.
pub enum Seelen {
    Package,
    Folder(PathBuf),
}

pub fn find() -> Option<Seelen> {
    let packages = PackageManager::new().and_then(|m| {
        m.FindPackagesByUserSecurityIdPackageFamilyName(&HSTRING::new(), &FAMILY.into())
    });
    if packages.is_ok_and(|all| all.into_iter().next().is_some()) {
        return Some(Seelen::Package);
    }
    [CURRENT_USER, LOCAL_MACHINE].into_iter().find_map(|root| {
        let key = root.open(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Seelen UI");
        let folder = key.ok()?.get_string("InstallLocation").ok()?;
        let folder = PathBuf::from(folder.trim_matches('"'));
        let there = folder.join("seelen-ui.exe").exists();
        there.then_some(Seelen::Folder(folder))
    })
}

pub fn install(say: &dyn Fn(&str)) -> Result<(), String> {
    say("Downloading Seelen UI (41 MB)");
    let file = std::env::temp_dir().join(format!("Seelen.UI_{VERSION}.msix"));
    let done = download(&file).and_then(|()| {
        say("Installing Seelen UI");
        add(&file)
    });
    let _ = std::fs::remove_file(&file);
    done
}

fn download(to: &Path) -> Result<(), String> {
    let (from, file) = (HSTRING::from(ADDRESS), HSTRING::from(to.as_os_str()));
    unsafe { URLDownloadToFileW(None, &from, &file, 0, None) }
        .map_err(|e| format!("Seelen UI could not be downloaded. {}", e.message()))?;
    let bytes = std::fs::read(to).map_err(|e| e.to_string())?;
    if sha256(&bytes) != SHA256 {
        return Err("The downloaded Seelen UI is not the expected file, so it was not installed. Please try again later.".into());
    }
    Ok(())
}

fn sha256(bytes: &[u8]) -> String {
    let mut hash = [0u8; 32];
    let _ = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, bytes, &mut hash) };
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

/// Windows checks the signature of the package itself.
fn add(file: &Path) -> Result<(), String> {
    let add = || {
        let uri = Uri::CreateUri(&HSTRING::from(file.as_os_str()))?;
        let result = PackageManager::new()?
            .AddPackageByUriAsync(&uri, &AddPackageOptions::new()?)?
            .join()?;
        result.ExtendedErrorCode()?.ok()
    };
    add().map_err(|e: windows::core::Error| {
        format!("Windows could not install Seelen UI. {}", e.message())
    })
}

/// Closes it the way its own menu does, and waits for its service too. Started before that has
/// ended, Seelen runs without one.
pub fn quit(seelen: &Seelen) -> Result<(), String> {
    if ITS.iter().all(|name| running(name).is_empty()) {
        return Ok(());
    }
    let asked = Command::new(tool(seelen, "slu.exe"))
        .arg("quit")
        .creation_flags(NO_WINDOW)
        .status();
    asked.map_err(|e| format!("Seelen UI could not be closed. {e}"))?;
    wait_for_end(&ITS, 25)
        .then_some(())
        .ok_or("Seelen UI did not close. Close it yourself and try again.".into())
}

/// Starts it and waits until it really runs.
pub fn start(seelen: &Seelen, say: &dyn Fn(&str)) -> Result<(), String> {
    if knows_service() {
        say("Starting Seelen UI");
        open(seelen)?;
    } else {
        // Its service needs an administrator the first time, and starts Seelen UI itself. Asked
        // for by Seelen UI, the question can hide behind other windows, and it gives up quickly.
        say("Starting Seelen UI. Windows asks for your permission, please say yes");
        start_service(seelen)?;
    }
    for _ in 0..3 {
        if stays(20) {
            return Ok(());
        }
        say("Starting Seelen UI once more");
        // Opening it while it runs would show its settings.
        if running(ITS[0]).is_empty() {
            open(seelen)?;
        }
    }
    Err("Seelen UI did not start. Open it from the Start menu, and say yes if Windows asks for your permission.".into())
}

/// Seelen UI's service was allowed before, and starts with Windows.
fn knows_service() -> bool {
    Command::new("schtasks.exe")
        .args(["/query", "/tn", r"\Seelen\Seelen UI Service"])
        .creation_flags(NO_WINDOW)
        .output()
        .is_ok_and(|o| o.status.success())
}

fn start_service(seelen: &Seelen) -> Result<(), String> {
    let service = HSTRING::from(tool(seelen, ITS[1]).as_os_str());
    let mut ask = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC,
        hwnd: crate::window::current(),
        lpVerb: w!("runas"),
        lpFile: PCWSTR(service.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut ask) }.map_err(|e| {
        format!("Seelen UI cannot run without your permission. Open this program again and say yes when Windows asks. {}", e.message())
    })
}

/// By its id. Explorer's list of programs does not have a new one yet, and says nothing about it.
fn open(seelen: &Seelen) -> Result<(), String> {
    let done = match seelen {
        Seelen::Package => unsafe {
            CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_ALL)
                .and_then(|windows: IApplicationActivationManager| {
                    let id = HSTRING::from(format!("{FAMILY}!App"));
                    windows.ActivateApplication(&id, &HSTRING::new(), AO_NONE)
                })
                .map(drop)
                .map_err(|e| e.message())
        },
        // Explorer starts it as the user, whoever runs this.
        Seelen::Folder(folder) => Command::new("explorer.exe")
            .arg(folder.join(ITS[0]))
            .spawn()
            .map(drop)
            .map_err(|e| e.to_string()),
    };
    done.map_err(|e| format!("Seelen UI could not be started. {e}"))
}

/// Both of its programs are there for 4 seconds on end. Without its service Seelen UI goes again.
fn stays(seconds: u64) -> bool {
    let start = Instant::now();
    let mut since = None;
    while start.elapsed() < Duration::from_secs(seconds) {
        if ITS.iter().any(|name| running(name).is_empty()) {
            since = None;
        } else if since.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(4) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    false
}

/// One of its programs, where it can be started from.
fn tool(seelen: &Seelen, name: &str) -> PathBuf {
    match seelen {
        Seelen::Package => local_data().join(r"Microsoft\WindowsApps").join(name),
        Seelen::Folder(folder) => folder.join(name),
    }
}

pub fn wait_for_end(names: &[&str], seconds: u64) -> bool {
    let start = Instant::now();
    while names.iter().any(|name| !running(name).is_empty()) {
        if start.elapsed() > Duration::from_secs(seconds) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    true
}

pub fn end(name: &str) {
    for id in running(name) {
        unsafe {
            if let Ok(process) = OpenProcess(PROCESS_TERMINATE, false, id) {
                let _ = TerminateProcess(process, 0);
                let _ = CloseHandle(process);
            }
        }
    }
    wait_for_end(&[name], 5);
}

pub fn running(name: &str) -> Vec<u32> {
    let mut found = Vec::new();
    unsafe {
        let Ok(all) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return found;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(all, &mut entry).is_ok();
        while more {
            let end = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
            if String::from_utf16_lossy(&entry.szExeFile[..end]).eq_ignore_ascii_case(name) {
                found.push(entry.th32ProcessID);
            }
            more = Process32NextW(all, &mut entry).is_ok();
        }
        let _ = CloseHandle(all);
    }
    found
}

pub fn local_data() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").unwrap_or_default().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_file_is_noticed() {
        let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        assert_eq!(sha256(b""), empty);
    }

    /// Needs the internet: `cargo test -- --ignored the_official_file`.
    #[test]
    #[ignore]
    fn the_official_file_is_the_expected_one() {
        let file = std::env::temp_dir().join("winloaf-setup-test.msix");
        let done = download(&file);
        let _ = std::fs::remove_file(&file);
        assert_eq!(done, Ok(()));
    }
}
