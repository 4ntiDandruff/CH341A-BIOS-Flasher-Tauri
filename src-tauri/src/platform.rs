use std::process::Command;

pub const CH341A_USB_ID: &str = "1a86:5512";

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn flashrom_bin() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "flashrom.exe"
    }
    #[cfg(not(target_os = "windows"))]
    {
        "flashrom"
    }
}

pub fn python_bin() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "python"
    }
    #[cfg(not(target_os = "windows"))]
    {
        "python3"
    }
}

// Hindari kilatan jendela konsol pada GUI Windows saat memanggil CLI eksternal.
pub fn new_command(program: &str) -> Command {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = Command::new(program);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    }
    #[cfg(not(target_os = "windows"))]
    {
        Command::new(program)
    }
}

pub fn check_ch341a_usb() -> bool {
    #[cfg(target_os = "windows")]
    {
        new_command("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "if (Get-PnpDevice -PresentOnly -InstanceId '*VID_1A86&PID_5512*' -ErrorAction SilentlyContinue) { exit 0 } else { exit 1 }",
            ])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(not(target_os = "windows"))]
    {
        new_command("lsusb")
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).contains(CH341A_USB_ID))
            .unwrap_or(false)
    }
}
