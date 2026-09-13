use windows::core::*;
use windows::Win32::System::Com::*;
use windows::Win32::Graphics::Imaging::*;
use std::path::Path;

fn main() -> Result<()> {
    let avif_path = "C:/Users/Demo/Pictures/GameShot/msedge_20260913_165948_HDR.avif";
    if !Path::new(avif_path).exists() {
        println!("File not found: {}", avif_path);
        return Ok(());
    }

    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok();
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        
        let path_hstring = HSTRING::from(avif_path);
        match factory.CreateDecoderFromFilename(
            &path_hstring,
            None,
            windows::Win32::Foundation::GENERIC_READ,
            WICDecodeMetadataCacheOnDemand,
        ) {
            Ok(decoder) => {
                let frame = decoder.GetFrame(0)?;
                let mut w = 0u32;
                let mut h = 0u32;
                frame.GetSize(&mut w, &mut h)?;
                println!("Successfully opened AVIF via WIC: {}x{}", w, h);
                let pixel_format = frame.GetPixelFormat()?;
                println!("Pixel format: {:?}", pixel_format);
            }
            Err(e) => {
                println!("WIC cannot decode this AVIF: {:?}", e);
            }
        }
    }
    Ok(())
}
