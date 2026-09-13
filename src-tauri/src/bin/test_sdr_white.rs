use windows::core::*;

fn main() -> Result<()> {
    // Test if we can query DisplayInformation or registry for SDR white level
    println!("Probing SDR White Level mechanisms...");

    // Check registry: HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\GraphicsDrivers\MonitorDataStore
    // or HKEY_CURRENT_USER\Control Panel\Desktop
    use windows::Win32::System::Registry::*;
    unsafe {
        let mut hkey = HKEY::default();
        let subkey = w!("Control Panel\\Desktop");
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey, Some(0), KEY_READ, &mut hkey).is_ok() {
            println!("Opened Desktop registry key");
            let _ = RegCloseKey(hkey);
        }
    }
    Ok(())
}
