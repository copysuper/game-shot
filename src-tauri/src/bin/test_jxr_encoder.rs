use windows::core::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Com::StructuredStorage::CreateStreamOnHGlobal;
use windows::Win32::Graphics::Imaging::*;
use std::time::Instant;

fn main() -> Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED).ok();
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;

        let width = 2560u32;
        let height = 1440u32;
        let row_pitch = width * 8;
        let buffer_size = (row_pitch * height) as usize;
        let fp16_data = vec![0x3C00u16; buffer_size / 2];

        let t_start = Instant::now();

        // 1. 创建内存 IStream
        let stream = CreateStreamOnHGlobal(windows::Win32::Foundation::HGLOBAL::default(), true)?;

        // 2. 创建 WIC JPEG XR 编码器
        let encoder = factory.CreateEncoder(&GUID_ContainerFormatWmp, std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;

        let mut frame_encode = None;
        let mut property_bag = None;
        encoder.CreateNewFrame(&mut frame_encode, &mut property_bag)?;
        let frame_encode = frame_encode.unwrap();
        frame_encode.Initialize(property_bag.as_ref())?;

        frame_encode.SetSize(width, height)?;
        let mut target_format = GUID_WICPixelFormat64bppRGBAHalf;
        frame_encode.SetPixelFormat(&mut target_format)?;

        let slice = std::slice::from_raw_parts(fp16_data.as_ptr() as *const u8, buffer_size);
        frame_encode.WritePixels(height, row_pitch, slice)?;

        frame_encode.Commit()?;
        encoder.Commit()?;

        // 3. 从 IStream 读取编码产物
        let mut current_pos = 0u64;
        stream.Seek(0, STREAM_SEEK_CUR, Some(&mut current_pos))?;
        let size = current_pos as usize;

        stream.Seek(0, STREAM_SEEK_SET, None)?;
        let mut out_bytes = vec![0u8; size];
        let mut bytes_read = 0u32;
        stream.Read(out_bytes.as_mut_ptr() as _, size as u32, Some(&mut bytes_read)).ok()?;

        let elapsed = t_start.elapsed().as_secs_f64() * 1000.0;
        println!("✨ WIC 纯内存 JPEG XR (.jxr) 编码完成！耗时: {:.2} ms, 字节大小: {} KB", elapsed, out_bytes.len() / 1024);
    }
    Ok(())
}
