use crate::config::log_line;
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

const RUN_KEY_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "KickNotifier";

pub fn apply(enabled: bool) {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok((key, _)) = hkcu.create_subkey(RUN_KEY_PATH) else {
        log_line("autostart: failed to open Run registry key");
        return;
    };

    if enabled {
        if let Ok(exe) = std::env::current_exe() {
            // Start straight in the tray on Windows login so no window flashes & RAM stays minimal
            let value = format!("\"{}\" --tray", exe.to_string_lossy());
            if let Err(e) = key.set_value(VALUE_NAME, &value) {
                log_line(&format!("autostart: failed to set registry value: {e}"));
            }
        }
    } else {
        let _ = key.delete_value(VALUE_NAME);
    }
}
