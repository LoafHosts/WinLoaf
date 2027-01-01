//! Where Snipping Tool saves. It keeps that in a list no other program can write to, so this
//! presses the button on its own settings page, which opens the usual window to pick a folder.

use std::thread::sleep;
use std::time::Duration;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{SW_SHOWNORMAL, SetForegroundWindow};
use windows::core::{BSTR, Interface, Result, w};

/// `of` is "recordings" or "screenshots". Says whether it got to the button.
pub fn pick(of: &str) -> bool {
    let button = match of {
        "recordings" => "AutoSaveRecordingsFolderPickerButton",
        "screenshots" => "AutoSaveScreenshotsFolderPickerButton",
        _ => return false,
    };
    // The way there, backwards: whichever is on screen already gets pressed.
    let way = [
        button,
        "SettingsMenuAppBarButton",
        "AppBarMoreOptionsButton",
    ];
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let tool = w!("shell:AppsFolder\\Microsoft.ScreenSketch_8wekyb3d8bbwe!App");
        ShellExecuteW(None, w!("open"), tool, None, None, SW_SHOWNORMAL);
        let class = CLSCTX_INPROC_SERVER;
        let Ok(ui) = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, class) else {
            return false;
        };
        for _ in 0..60 {
            sleep(Duration::from_millis(100));
            let next = way.iter().find_map(|id| Some((id, find(&ui, id).ok()?)));
            let Some((id, found)) = next else { continue };
            if press(&found).is_ok() && *id == button {
                return true;
            }
            // Its next part needs a moment to unfold.
            sleep(Duration::from_millis(250));
        }
    }
    false
}

/// A button in one of Snipping Tool's windows, by its name inside the program.
unsafe fn find(ui: &IUIAutomation, id: &str) -> Result<IUIAutomationElement> {
    unsafe {
        let class = ui.CreatePropertyCondition(UIA_ClassNamePropertyId, &"XamlWindow".into())?;
        let id = ui.CreatePropertyCondition(UIA_AutomationIdPropertyId, &BSTR::from(id).into())?;
        let windows = ui.GetRootElement()?.FindAll(TreeScope_Children, &class)?;
        for i in 0..windows.Length()? {
            let window = windows.GetElement(i)?;
            if let Ok(found) = window.FindFirst(TreeScope_Descendants, &id) {
                let _ = SetForegroundWindow(window.CurrentNativeWindowHandle()?);
                return Ok(found);
            }
        }
        Err(windows::core::Error::empty())
    }
}

unsafe fn press(button: &IUIAutomationElement) -> Result<()> {
    unsafe {
        let pattern = button.GetCurrentPattern(UIA_InvokePatternId)?;
        pattern.cast::<IUIAutomationInvokePattern>()?.Invoke()
    }
}
