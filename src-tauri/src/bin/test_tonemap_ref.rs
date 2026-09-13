use windows::core::*;
use windows::Win32::System::Com::*;
use windows::Win32::Graphics::Imaging::*;

fn main() -> Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED).ok();
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;

        let avif_path = "C:/Users/Demo/Pictures/GameShot/msedge_20260913_165948_HDR.avif";
        let h_path = HSTRING::from(avif_path);
        let decoder = factory.CreateDecoderFromFilename(
            &h_path,
            None,
            windows::Win32::Foundation::GENERIC_READ,
            WICDecodeMetadataCacheOnDemand,
        )?;

        let frame = decoder.GetFrame(0)?;
        let mut w = 0u32;
        let mut h = 0u32;
        frame.GetSize(&mut w, &mut h)?;

        let converter = factory.CreateFormatConverter()?;
        converter.Initialize(
            &frame,
            &GUID_WICPixelFormat128bppRGBAFloat,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;

        let (width, height) = (w as usize, h as usize);
        let mut float_pixels = vec![0f32; width * height * 4];
        let row_pitch = (width * 16) as u32;
        let byte_slice = std::slice::from_raw_parts_mut(float_pixels.as_mut_ptr() as *mut u8, width * height * 16);
        converter.CopyPixels(std::ptr::null(), row_pitch, byte_slice)?;

        let mut out_rgba = vec![0u8; width * height * 4];

        for i in 0..(width * height) {
            let idx = i * 4;
            let r = float_pixels[idx].max(0.0);
            let g = float_pixels[idx + 1].max(0.0);
            let b = float_pixels[idx + 2].max(0.0);

            let (tr, tg, tb) = dice_tonemap_with_desat(r, g, b);
            out_rgba[idx] = linear_to_srgb(tr);
            out_rgba[idx + 1] = linear_to_srgb(tg);
            out_rgba[idx + 2] = linear_to_srgb(tb);
            out_rgba[idx + 3] = 255;
        }

        image::save_buffer(
            "test_output/test_desat_dice.png",
            &out_rgba,
            width as u32,
            height as u32,
            image::ColorType::Rgba8,
        ).expect("Failed to save output");
        println!("Saved result to test_output/test_desat_dice.png");

        // Check cyan count (R < 50, G > 200, B > 200)
        let mut cyan_count = 0;
        for y in (height / 3)..(height * 2 / 3) {
            for x in (width / 4)..(width * 3 / 4) {
                let idx = (y * width + x) * 4;
                let r = out_rgba[idx];
                let g = out_rgba[idx + 1];
                let b = out_rgba[idx + 2];
                if g > 200 && b > 200 && r < 50 {
                    cyan_count += 1;
                }
            }
        }
        println!("Cyan pixel count with Highlight Desaturation: {}", cyan_count);
    }
    Ok(())
}

#[inline(always)]
fn dice_tonemap_with_desat(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max_ch = r.max(g).max(b);
    if max_ch <= 0.0 {
        return (0.0, 0.0, 0.0);
    }

    const KNEE: f32 = 0.75;
    const MAX_LUM: f32 = 12.5;

    let mapped_max = if max_ch <= KNEE {
        max_ch
    } else {
        let t = ((max_ch - KNEE) / (MAX_LUM - KNEE)).clamp(0.0, 1.0);
        let s = t / (t + (1.0 - t) * 0.5);
        KNEE + (1.0 - KNEE) * s
    };

    let scale = mapped_max / max_ch;
    let mut cr = r * scale;
    let mut cg = g * scale;
    let mut cb = b * scale;

    // Highlight desaturation towards white
    if mapped_max > 0.75 {
        let t = ((mapped_max - 0.75) / 0.25).clamp(0.0, 1.0);
        let blend = t * t * 0.85; // smooth roll off towards white
        cr = cr * (1.0 - blend) + mapped_max * blend;
        cg = cg * (1.0 - blend) + mapped_max * blend;
        cb = cb * (1.0 - blend) + mapped_max * blend;
    }

    (cr, cg, cb)
}

#[inline(always)]
fn linear_to_srgb(x: f32) -> u8 {
    let c = x.clamp(0.0, 1.0);
    let srgb = if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (srgb * 255.0 + 0.5).clamp(0.0, 255.0) as u8
}
