use windows::core::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn main() -> Result<()> {
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        let mut adapter_idx = 0;
        while let Ok(adapter) = factory.EnumAdapters1(adapter_idx) {
            adapter_idx += 1;
            let mut out_idx = 0;
            while let Ok(out) = adapter.EnumOutputs(out_idx) {
                out_idx += 1;
                if let Ok(out6) = out.cast::<IDXGIOutput6>() {
                    let desc1 = out6.GetDesc1()?;
                    println!("Monitor: Attached={}, Bits={}, ColorSpace={:?}",
                        desc1.AttachedToDesktop.as_bool(), desc1.BitsPerColor, desc1.ColorSpace);
                    println!("  MinLuminance:             {}", desc1.MinLuminance);
                    println!("  MaxLuminance:             {}", desc1.MaxLuminance);
                    println!("  MaxFullFrameLuminance:    {}", desc1.MaxFullFrameLuminance);
                }
            }
        }
    }
    Ok(())
}
