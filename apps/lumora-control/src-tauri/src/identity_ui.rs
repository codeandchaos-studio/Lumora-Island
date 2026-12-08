use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;

use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat32bppPBGRA,
    IWICBitmapClipper, IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom,
    WICDecodeMetadataCacheOnDemand, WICRect,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree,
};
use windows::Win32::UI::Shell::{
    Common::COMDLG_FILTERSPEC, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FileOpenDialog,
    IFileOpenDialog, SIGDN_FILESYSPATH,
};
use windows::core::PCWSTR;

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

pub fn pick_portrait_image() -> Option<PathBuf> {
    pick_file_with_filter("Choose Portrait Image", "Images (*.png; *.jpg; *.jpeg)", "*.png;*.jpg;*.jpeg;*.webp;*.bmp")
}

pub fn pick_any_file() -> Option<PathBuf> {
    pick_file_with_filter("Add File to Lumora Shelf", "All Files (*.*)", "*.*")
}

fn pick_file_with_filter(title_str: &str, filter_name: &str, filter_spec: &str) -> Option<PathBuf> {
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let _ = dialog.SetOptions(FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST);
        let title = wide(title_str);
        let _ = dialog.SetTitle(PCWSTR(title.as_ptr()));
        let fname = wide(filter_name);
        let fspec = wide(filter_spec);
        let filters = [COMDLG_FILTERSPEC {
            pszName: PCWSTR(fname.as_ptr()),
            pszSpec: PCWSTR(fspec.as_ptr()),
        }];
        let _ = dialog.SetFileTypes(&filters);
        if dialog.Show(None).is_err() {
            return None;
        }
        let item = dialog.GetResult().ok()?;
        let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let len = (0usize..).find(|&i| *pwstr.0.add(i) == 0).unwrap_or(0);
        let path_str = String::from_utf16_lossy(std::slice::from_raw_parts(pwstr.0, len));
        CoTaskMemFree(Some(pwstr.0.cast()));
        Some(PathBuf::from(path_str))
    }
}

/// Center-crops any supported image to 128x128 circular PNG bytes using WIC.
pub fn crop_portrait_to_circle_png(path: &PathBuf) -> Result<Vec<u8>, String> {
    let raw = std::fs::read(path).map_err(|e| format!("Could not read image: {e}"))?;
    unsafe {
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                .map_err(|_| "WIC initialization failed".to_string())?;
        let in_stream = wic
            .CreateStream()
            .map_err(|_| "WIC stream creation failed".to_string())?;
        in_stream
            .InitializeFromMemory(&raw)
            .map_err(|_| "Unsupported image bytes".to_string())?;
        let decoder = wic
            .CreateDecoderFromStream(&in_stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
            .map_err(|_| "Could not decode image format".to_string())?;
        let frame = decoder
            .GetFrame(0)
            .map_err(|_| "Missing image frame".to_string())?;

        let (mut iw, mut ih) = (0u32, 0u32);
        frame
            .GetSize(&mut iw, &mut ih)
            .map_err(|_| "Failed reading dimensions".to_string())?;
        if iw == 0 || ih == 0 {
            return Err("Empty image dimensions".to_string());
        }

        let min_side = iw.min(ih);
        let crop_rc = WICRect {
            X: ((iw - min_side) / 2) as i32,
            Y: ((ih - min_side) / 2) as i32,
            Width: min_side as i32,
            Height: min_side as i32,
        };
        let clipper: IWICBitmapClipper = wic
            .CreateBitmapClipper()
            .map_err(|_| "WIC clipper failed".to_string())?;
        clipper
            .Initialize(&frame, &crop_rc)
            .map_err(|_| "Crop initialization failed".to_string())?;

        let scaler = wic
            .CreateBitmapScaler()
            .map_err(|_| "WIC scaler failed".to_string())?;
        scaler
            .Initialize(
                &clipper,
                128,
                128,
                windows::Win32::Graphics::Imaging::WICBitmapInterpolationModeFant,
            )
            .map_err(|_| "Resize failed".to_string())?;

        let conv = wic
            .CreateFormatConverter()
            .map_err(|_| "WIC converter failed".to_string())?;
        conv.Initialize(
            &scaler,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )
        .map_err(|_| "Pixel conversion failed".to_string())?;

        let size = 128u32;
        let stride = size * 4;
        let mut px = vec![0u8; (stride * size) as usize];
        conv.CopyPixels(std::ptr::null(), stride, &mut px)
            .map_err(|_| "Pixel copy failed".to_string())?;

        // Apply crisp antialiased circular alpha mask
        let center = 63.5f32;
        let rad = 62.0f32;
        for y in 0..size {
            for x in 0..size {
                let dx = x as f32 - center;
                let dy = y as f32 - center;
                let dist = (dx * dx + dy * dy).sqrt();
                let mask_a = (rad - dist + 0.5).clamp(0.0, 1.0);
                let idx = ((y * size + x) * 4) as usize;
                px[idx] = ((px[idx] as f32) * mask_a) as u8;
                px[idx + 1] = ((px[idx + 1] as f32) * mask_a) as u8;
                px[idx + 2] = ((px[idx + 2] as f32) * mask_a) as u8;
                px[idx + 3] = ((px[idx + 3] as f32) * mask_a) as u8;
            }
        }

        // Encode back to PNG in memory via IStream
        let out_stream = windows::Win32::UI::Shell::SHCreateMemStream(None)
            .ok_or_else(|| "Failed creating output memory stream".to_string())?;
        let encoder = wic
            .CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())
            .map_err(|_| "Failed creating PNG encoder".to_string())?;
        encoder
            .Initialize(
                &out_stream,
                windows::Win32::Graphics::Imaging::WICBitmapEncoderNoCache,
            )
            .map_err(|_| "PNG encoder init failed".to_string())?;
        let mut enc_frame = None;
        encoder
            .CreateNewFrame(&mut enc_frame, std::ptr::null_mut())
            .map_err(|_| "CreateNewFrame failed".to_string())?;
        let enc_frame = enc_frame.ok_or_else(|| "Missing PNG frame".to_string())?;
        enc_frame
            .Initialize(None)
            .map_err(|_| "Frame init failed".to_string())?;
        enc_frame
            .SetSize(size, size)
            .map_err(|_| "SetSize failed".to_string())?;
        let mut pf = GUID_WICPixelFormat32bppPBGRA;
        let _ = enc_frame.SetPixelFormat(&mut pf);
        enc_frame
            .WritePixels(size, stride, &px)
            .map_err(|_| "WritePixels failed".to_string())?;
        enc_frame
            .Commit()
            .map_err(|_| "Frame commit failed".to_string())?;
        encoder
            .Commit()
            .map_err(|_| "Encoder commit failed".to_string())?;

        let mut stat = Default::default();
        out_stream
            .Stat(&mut stat, windows::Win32::System::Com::STATFLAG_NONAME)
            .map_err(|_| "Stream Stat failed".to_string())?;
        let total = stat.cbSize as usize;
        let _ = out_stream.Seek(0, windows::Win32::System::Com::STREAM_SEEK_SET, None);
        let mut out_bytes = vec![0u8; total];
        let mut read = 0u32;
        let _ = out_stream.Read(out_bytes.as_mut_ptr().cast(), total as u32, Some(&mut read));
        out_bytes.truncate(read as usize);
        Ok(out_bytes)
    }
}

pub fn open_folder_or_url(target: &str) {
    let tw = wide(target);
    let verb = wide("open");
    unsafe {
        windows::Win32::UI::Shell::ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(tw.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            windows::Win32::UI::WindowsAndMessaging::SW_SHOW,
        );
    }
}
