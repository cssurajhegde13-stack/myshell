//! Hanging up: pressing the button for it in the program's own window.
use crate::util::hwnd;
use std::time::Duration;
use windows::core::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;

/// Slow. Whether such a button was found and pressed.
pub fn press(windows: &[isize], names: &[&str]) -> bool {
    let go = || -> Result<bool> {
        unsafe {
            let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_ALL)?;
            let button = ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ButtonControlTypeId.0))?;
            // Programs made of web pages only describe themselves once somebody has asked.
            for turn in 0..6 {
                if turn > 0 {
                    std::thread::sleep(Duration::from_millis(350));
                }
                for h in windows {
                    let Ok(root) = ui.ElementFromHandle(hwnd(*h)) else { continue };
                    for n in names {
                        let named = ui.CreatePropertyConditionEx(UIA_NamePropertyId, &VARIANT::from(*n), PropertyConditionFlags_IgnoreCase)?;
                        let both = ui.CreateAndCondition(&button, &named)?;
                        let Ok(b) = root.FindFirst(TreeScope_Descendants, &both) else { continue };
                        if let Ok(p) = b.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
                            p.Invoke()?;
                            return Ok(true);
                        }
                    }
                }
            }
            Ok(false)
        }
    };
    !names.is_empty() && !windows.is_empty() && go().unwrap_or(false)
}

#[cfg(test)]
mod tests {
    /// Needs a window whose handle is in `MYSHELL_WINDOW` and that has a button "Disconnect".
    #[test]
    #[ignore]
    fn presses_the_button() {
        let h = std::env::var("MYSHELL_WINDOW").unwrap().parse().unwrap();
        crate::util::thread("com", || {});
        unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED).unwrap() };
        assert!(!super::press(&[h], &["Something else"]));
        assert!(super::press(&[h], &["disconnect"]));
    }
}
