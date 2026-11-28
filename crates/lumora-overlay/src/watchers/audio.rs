use std::f32::consts::PI;
use std::time::{Duration, Instant};

use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, IAudioCaptureClient, IAudioClient,
    IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eConsole, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize,
};

use crate::state::{GLOBAL_STATE, SPECTRUM_BANDS};
use crate::watchers::should_stop;

pub fn spawn() {
    std::thread::spawn(volume_loop);
    std::thread::spawn(spectrum_loop);
}

fn volume_loop() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let mut last_vol = -1.0f32;
        let mut last_muted = false;
        let mut initialized = false;

        while !should_stop() {
            if let Ok(enumerator) =
                CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
            {
                if let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) {
                    if let Ok(ep) = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                        let vol = ep.GetMasterVolumeLevelScalar().unwrap_or(0.5);
                        let muted = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);

                        if !initialized {
                            last_vol = vol;
                            last_muted = muted;
                            initialized = true;
                            let mut st = GLOBAL_STATE.lock().unwrap();
                            st.volume.level = vol;
                            st.volume.muted = muted;
                            st.audio_muted = muted;
                        } else if (vol - last_vol).abs() > 0.005 || muted != last_muted {
                            last_vol = vol;
                            last_muted = muted;
                            let mut st = GLOBAL_STATE.lock().unwrap();
                            st.volume.level = vol;
                            st.volume.muted = muted;
                            st.audio_muted = muted;
                            st.volume.until = Some(Instant::now() + Duration::from_millis(1700));
                        }
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(55));
        }
        CoUninitialize();
    }
}

fn spectrum_loop() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        while !should_stop() {
            if let Err(()) = run_loopback_session() {
                std::thread::sleep(Duration::from_millis(750));
            }
        }
        CoUninitialize();
    }
}

unsafe fn run_loopback_session() -> Result<(), ()> {
    let enumerator: IMMDeviceEnumerator =
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|_| ())?;
    let device = enumerator
        .GetDefaultAudioEndpoint(eRender, eConsole)
        .map_err(|_| ())?;
    let client: IAudioClient = device.Activate(CLSCTX_ALL, None).map_err(|_| ())?;
    let fmt_ptr = client.GetMixFormat().map_err(|_| ())?;
    if fmt_ptr.is_null() {
        return Err(());
    }
    let fmt = *fmt_ptr;
    let channels = fmt.nChannels.max(1) as usize;
    let is_float = fmt.wFormatTag == 3 || fmt.wBitsPerSample == 32;

    let init_res = client.Initialize(
        AUDCLNT_SHAREMODE_SHARED,
        AUDCLNT_STREAMFLAGS_LOOPBACK,
        200_000, // 20ms buffer
        0,
        fmt_ptr,
        None,
    );
    CoTaskMemFree(Some(fmt_ptr.cast()));
    init_res.map_err(|_| ())?;

    let capture: IAudioCaptureClient = client.GetService().map_err(|_| ())?;
    client.Start().map_err(|_| ())?;

    const FFT_N: usize = 512;
    let mut ring = [0.0f32; FFT_N];
    let mut write_idx = 0usize;
    let mut smoothed = [0.0f32; SPECTRUM_BANDS];

    while !should_stop() {
        let packet_len = capture.GetNextPacketSize().unwrap_or(0);
        if packet_len == 0 {
            // Decay gently during silence
            for b in &mut smoothed {
                *b *= 0.86;
            }
            GLOBAL_STATE.lock().unwrap().spectrum_bands = smoothed;
            std::thread::sleep(Duration::from_millis(16));
            continue;
        }

        while let Ok(avail) = capture.GetNextPacketSize() {
            if avail == 0 {
                break;
            }
            let mut data_ptr: *mut u8 = std::ptr::null_mut();
            let mut num_frames = 0u32;
            let mut flags = 0u32;
            if capture
                .GetBuffer(&mut data_ptr, &mut num_frames, &mut flags, None, None)
                .is_err()
            {
                break;
            }
            if !data_ptr.is_null() && num_frames > 0 {
                if (flags & 0x2) != 0 {
                    // AUDCLNT_BUFFERFLAGS_SILENT
                    for _ in 0..num_frames {
                        ring[write_idx] = 0.0;
                        write_idx = (write_idx + 1) % FFT_N;
                    }
                } else if is_float {
                    let samples = std::slice::from_raw_parts(
                        data_ptr as *const f32,
                        num_frames as usize * channels,
                    );
                    for frame in samples.chunks_exact(channels) {
                        let mono: f32 = frame.iter().sum::<f32>() / channels as f32;
                        ring[write_idx] = mono;
                        write_idx = (write_idx + 1) % FFT_N;
                    }
                } else {
                    let samples = std::slice::from_raw_parts(
                        data_ptr as *const i16,
                        num_frames as usize * channels,
                    );
                    for frame in samples.chunks_exact(channels) {
                        let mono: f32 =
                            frame.iter().map(|&s| s as f32 / 32768.0).sum::<f32>() / channels as f32;
                        ring[write_idx] = mono;
                        write_idx = (write_idx + 1) % FFT_N;
                    }
                }
            }
            let _ = capture.ReleaseBuffer(num_frames);
        }

        // Compute Hann-windowed radix-2 FFT magnitudes
        let mut re = [0.0f32; FFT_N];
        let mut im = [0.0f32; FFT_N];
        for i in 0..FFT_N {
            let w = 0.5 * (1.0 - (2.0 * PI * i as f32 / (FFT_N - 1) as f32).cos());
            re[i] = ring[(write_idx + i) % FFT_N] * w;
        }
        fft_in_place(&mut re, &mut im);

        let max_bin = FFT_N / 2;
        for band in 0..SPECTRUM_BANDS {
            let f0 = (band as f32 / SPECTRUM_BANDS as f32).powf(1.65);
            let f1 = ((band + 1) as f32 / SPECTRUM_BANDS as f32).powf(1.65);
            let lo = (1 + (f0 * (max_bin - 2) as f32) as usize).min(max_bin - 1);
            let hi = (lo + 1).max(1 + (f1 * (max_bin - 2) as f32) as usize).min(max_bin);
            let mut sum = 0.0f32;
            for bin in lo..hi {
                let mag = (re[bin] * re[bin] + im[bin] * im[bin]).sqrt() / (FFT_N as f32 * 0.25);
                sum += mag;
            }
            let avg = sum / (hi - lo).max(1) as f32;
            let scaled = (avg * 2.8).sqrt().clamp(0.0, 1.0);
            let atk = if scaled > smoothed[band] { 0.45 } else { 0.22 };
            smoothed[band] = smoothed[band] + (scaled - smoothed[band]) * atk;
        }
        GLOBAL_STATE.lock().unwrap().spectrum_bands = smoothed;
        std::thread::sleep(Duration::from_millis(16));
    }

    let _ = client.Stop();
    let _ = eCapture;
    Ok(())
}

fn fft_in_place(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2usize;
    while len <= n {
        let half = len / 2;
        let angle = -2.0 * PI / len as f32;
        let wlen_re = angle.cos();
        let wlen_im = angle.sin();
        let mut i = 0;
        while i < n {
            let mut w_re = 1.0f32;
            let mut w_im = 0.0f32;
            for k in 0..half {
                let u_re = re[i + k];
                let u_im = im[i + k];
                let v_re = re[i + k + half] * w_re - im[i + k + half] * w_im;
                let v_im = re[i + k + half] * w_im + im[i + k + half] * w_re;
                re[i + k] = u_re + v_re;
                im[i + k] = u_im + v_im;
                re[i + k + half] = u_re - v_re;
                im[i + k + half] = u_im - v_im;
                let next_re = w_re * wlen_re - w_im * wlen_im;
                w_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_re;
            }
            i += len;
        }
        len <<= 1;
    }
}
