//! Reading the words in a picture, with what Windows brings along for that. Nothing leaves the computer.
use crate::image::Pixels;
use windows::core::*;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;

/// Small letters are read better when they are larger, but only up to a size.
fn zoom(w: u32, h: u32, most: u32) -> f32 {
    let side = w.max(h).max(1) as f32;
    let k: f32 = if side < 1300.0 { 3.0 } else { 2.0 };
    k.min(most as f32 / side)
}

/// The lines from top to bottom; empty if there are none. An error means that Windows has no language to read with.
/// Takes a moment, so not on the thread of the interface.
pub fn read(p: &Pixels) -> Result<String> {
    let _ = unsafe { windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED) };
    let k = zoom(p.w, p.h, OcrEngine::MaxImageDimension()?);
    let p = crate::image::stretch(p, ((p.w as f32 * k) as u32).max(1), ((p.h as f32 * k) as u32).max(1))?;
    let w = DataWriter::new()?;
    w.WriteBytes(&p.bgra)?;
    let b = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(&w.DetachBuffer()?, BitmapPixelFormat::Bgra8, p.w as i32, p.h as i32, BitmapAlphaMode::Premultiplied)?;
    let engine = OcrEngine::TryCreateFromUserProfileLanguages().or_else(|_| OcrEngine::TryCreateFromLanguage(&OcrEngine::AvailableRecognizerLanguages()?.GetAt(0)?))?;
    let mut out = vec![];
    for l in engine.RecognizeAsync(&b)?.join()?.Lines()? {
        let t = l.Text()?.to_string_lossy();
        if !t.trim().is_empty() {
            out.push(t.trim().to_string());
        }
    }
    // What every program understands as new lines.
    Ok(out.join("\r\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pictures_never_get_too_large_to_be_read() {
        for (w, h) in [(1, 1), (40, 900), (1920, 1080), (7000, 300), (20_000, 20_000)] {
            let k = zoom(w, h, 10_000);
            assert!(k > 0.0 && w.max(h) as f32 * k <= 10_001.0, "{w}x{h}");
        }
        assert!(zoom(600, 200, 10_000) > 2.0);
    }
    #[test]
    fn an_empty_picture_says_nothing() {
        let p = Pixels { w: 60, h: 40, bgra: vec![255; 60 * 40 * 4] };
        // Not every computer has a language to read with.
        assert!(read(&p).is_ok_and(|t| t.is_empty()) || OcrEngine::AvailableRecognizerLanguages().unwrap().Size().unwrap() == 0);
    }
}
