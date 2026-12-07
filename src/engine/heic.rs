//! HEIC/HEIF 解码：使用各平台原生能力，不引入外部 C 库。
//! macOS: 系统 sips 命令转 PNG；Windows: WIC（Windows Imaging Component）。
//! 其他平台返回 None，调用方回退到普通格式解码。

use image::RgbImage;

pub fn decode_heic(path: &std::path::Path) -> Option<RgbImage> {
    #[cfg(target_os = "macos")]
    {
        macos::decode(path)
    }
    #[cfg(target_os = "windows")]
    {
        windows_impl::decode(path)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = path;
        None
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::RgbImage;
    use std::path::Path;

    /// 用系统自带的 sips 把 HEIC 转成临时 PNG，再用 image 解码。sips 稳定支持 HEIC。
    pub fn decode(path: &Path) -> Option<RgbImage> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let tmp = std::env::temp_dir().join(format!("ps_heic_{}_{}.png", std::process::id(), nanos));
        let status = std::process::Command::new("/usr/bin/sips")
            .args(["-s", "format", "png", path.to_str()?, "--out", tmp.to_str()?])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .ok()?;
        if !status.success() {
            let _ = std::fs::remove_file(&tmp);
            return None;
        }
        let out = image::open(&tmp).ok().map(|i| i.to_rgb8());
        let _ = std::fs::remove_file(&tmp);
        out
    }
}

#[cfg(target_os = "windows")]
mod windows_impl {
    use super::RgbImage;
    use std::path::Path;

    use windows::core::HSTRING;
    use windows::Win32::Foundation::GENERIC_READ;
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, IWICImagingFactory, WICBitmapDitherTypeNone,
        WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand, GUID_WICPixelFormat24bppBGR,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
    };

    /// 用 WIC 解码 HEIC（Windows 10/11 自带 HEIF 解码器，可能需装 HEIF 图像扩展）。
    pub fn decode(path: &Path) -> Option<RgbImage> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
            let fname = HSTRING::from(path.to_string_lossy().to_string());
            let decoder = factory
                .CreateDecoderFromFilename(&fname, None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)
                .ok()?;
            let frame = decoder.GetFrame(0).ok()?;
            let converter = factory.CreateFormatConverter().ok()?;
            converter
                .Initialize(
                    &frame,
                    &GUID_WICPixelFormat24bppBGR,
                    WICBitmapDitherTypeNone,
                    None,
                    0.0,
                    WICBitmapPaletteTypeCustom,
                )
                .ok()?;
            let mut w = 0u32;
            let mut h = 0u32;
            converter.GetSize(&mut w, &mut h).ok()?;
            let stride = w * 3;
            let mut buf = vec![0u8; (stride * h) as usize];
            converter.CopyPixels(std::ptr::null(), stride, &mut buf).ok()?;
            let mut out = RgbImage::new(w, h);
            for y in 0..h as usize {
                for x in 0..w as usize {
                    let i = y * stride as usize + x * 3;
                    out.put_pixel(x as u32, y as u32, image::Rgb([buf[i + 2], buf[i + 1], buf[i]]));
                }
            }
            Some(out)
        }
    }
}
