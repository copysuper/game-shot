use windows::core::*;

fn main() -> Result<()> {
    let mut capturer = gameshot_capture::DxgiCapturer::new().unwrap();
    let frame = capturer.capture_frame().unwrap();
    println!("Capturer is_hdr_display: {}", capturer.is_hdr_display);
    println!("Capturer format: {:?}", capturer.format);
    println!("Captured frame format: {:?}", frame.format);
    println!("Captured frame dimensions: {}x{}, row_pitch: {}, width*4: {}", frame.width, frame.height, frame.row_pitch, frame.width * 4);

    assert_eq!(frame.format, gameshot_capture::ScreenColorFormat::SdrBgra8);

    let mut rgba = vec![0u8; frame.width * frame.height * 4];
    gameshot_capture::swizzle_bgra_to_rgba(
        &frame.data,
        &mut rgba,
        frame.width,
        frame.height,
        frame.row_pitch,
    );

    let png_bytes = gameshot_capture::encode_sdr_image(
        frame.width,
        frame.height,
        &rgba,
        gameshot_capture::SdrFormat::Png,
        90,
    ).unwrap();

    std::fs::create_dir_all("test_output").ok();
    std::fs::write("test_output/inspect_sdr_capture.png", &png_bytes).unwrap();
    println!("Successfully captured and encoded pure SDR PNG ({} bytes, {}x{})!", png_bytes.len(), frame.width, frame.height);

    Ok(())
}

