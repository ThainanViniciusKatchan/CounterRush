use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

use crate::WindowsApiError;

pub const OUTPUT_CHANNELS: u16 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioLoopbackInfo {
    pub pipe_path: String,
    pub sample_rate: u32,
    pub channels: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ParsedSampleFormat {
    F32,
    I16,
    I24,
    I32,
}

impl ParsedSampleFormat {
    pub(crate) fn bytes_per_sample(self) -> usize {
        match self {
            Self::F32 => 4,
            Self::I16 => 2,
            Self::I24 => 3,
            Self::I32 => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ParsedWaveFormat {
    pub sample_rate: u32,
    pub channels: u16,
    pub sample_format: ParsedSampleFormat,
}

#[inline]
fn read_sample_as_f32(raw: &[u8], offset: usize, fmt: ParsedSampleFormat) -> f32 {
    let val = match fmt {
        ParsedSampleFormat::F32 => {
            let bytes: [u8; 4] = raw[offset..offset + 4].try_into().unwrap_or([0; 4]);
            f32::from_le_bytes(bytes)
        }
        ParsedSampleFormat::I16 => {
            let bytes: [u8; 2] = raw[offset..offset + 2].try_into().unwrap_or([0; 2]);
            i16::from_le_bytes(bytes) as f32 / 32_768.0
        }
        ParsedSampleFormat::I24 => {
            let b0 = raw[offset] as i32;
            let b1 = (raw[offset + 1] as i32) << 8;
            let b2 = (raw[offset + 2] as i32) << 16;
            let signed = ((b0 | b1 | b2) << 8) >> 8;
            signed as f32 / 8_388_608.0
        }
        ParsedSampleFormat::I32 => {
            let bytes: [u8; 4] = raw[offset..offset + 4].try_into().unwrap_or([0; 4]);
            i32::from_le_bytes(bytes) as f32 / 2_147_483_648.0
        }
    };
    if val.is_finite() {
        val
    } else {
        0.0
    }
}

pub(crate) fn convert_mix_samples_to_stereo_f32(
    raw: &[u8],
    frames: usize,
    fmt: &ParsedWaveFormat,
    out: &mut Vec<f32>,
) {
    let channels = usize::from(fmt.channels);
    if channels == 0 || frames == 0 {
        return;
    }

    let bps = fmt.sample_format.bytes_per_sample();
    let frame_bytes = channels.saturating_mul(bps);
    if frame_bytes == 0 {
        return;
    }

    let available_frames = (raw.len() / frame_bytes).min(frames);
    out.reserve(available_frames * 2);

    const SURROUND_WEIGHT: f32 = 0.707_106_77;

    for frame_idx in 0..available_frames {
        let base = frame_idx * frame_bytes;
        let sample = |ch: usize| read_sample_as_f32(raw, base + ch * bps, fmt.sample_format);

        let (left, right) = match channels {
            1 => {
                let mono = sample(0);
                (mono, mono)
            }
            2 => (sample(0), sample(1)),
            4 => {
                let fl = sample(0);
                let fr = sample(1);
                let bl = sample(2);
                let br = sample(3);
                (fl + SURROUND_WEIGHT * bl, fr + SURROUND_WEIGHT * br)
            }
            ch if ch >= 6 => {
                // Ordem WAVEFORMATEXTENSIBLE padrão: FL, FR, FC, LFE, BL/SL, BR/SR, [SL, SR]
                let fl = sample(0);
                let fr = sample(1);
                let fc = sample(2);
                let bl = sample(4);
                let br = sample(5);
                let mut l = fl + SURROUND_WEIGHT * fc + SURROUND_WEIGHT * bl;
                let mut r = fr + SURROUND_WEIGHT * fc + SURROUND_WEIGHT * br;
                if ch >= 8 {
                    l += SURROUND_WEIGHT * sample(6);
                    r += SURROUND_WEIGHT * sample(7);
                }
                (l, r)
            }
            ch => {
                let mut l = 0.0f32;
                let mut r = 0.0f32;
                let mut lc = 0u32;
                let mut rc = 0u32;
                for c in 0..ch {
                    if c % 2 == 0 {
                        l += sample(c);
                        lc += 1;
                    } else {
                        r += sample(c);
                        rc += 1;
                    }
                }
                if lc > 0 {
                    l /= lc as f32;
                }
                if rc > 0 {
                    r /= rc as f32;
                }
                (l, r)
            }
        };

        out.push(left.clamp(-1.0, 1.0));
        out.push(right.clamp(-1.0, 1.0));
    }
}

pub(crate) fn resample_stereo_linear(
    input: &[f32],
    src_rate: u32,
    dst_rate: u32,
    out: &mut Vec<f32>,
) {
    if input.len() < 2 || src_rate == 0 || dst_rate == 0 {
        return;
    }
    if src_rate == dst_rate {
        out.extend_from_slice(input);
        return;
    }

    let in_frames = input.len() / 2;
    let out_frames = ((in_frames as u64).saturating_mul(u64::from(dst_rate)) / u64::from(src_rate))
        .max(1) as usize;
    let ratio = src_rate as f64 / dst_rate as f64;
    out.reserve(out_frames * 2);

    for i in 0..out_frames {
        let pos = i as f64 * ratio;
        let idx0 = (pos.floor() as usize).min(in_frames - 1);
        let idx1 = (idx0 + 1).min(in_frames - 1);
        let frac = (pos - idx0 as f64) as f32;

        let l0 = input[idx0 * 2];
        let r0 = input[idx0 * 2 + 1];
        let l1 = input[idx1 * 2];
        let r1 = input[idx1 * 2 + 1];

        out.push(l0 + (l1 - l0) * frac);
        out.push(r0 + (r1 - r0) * frac);
    }
}

#[cfg(windows)]
mod win32_impl {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::sync::atomic::AtomicU64;
    use std::time::{Duration, Instant};

    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::{
        CloseHandle, ERROR_IO_PENDING, ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE,
        RPC_E_CHANGED_MODE, S_FALSE, S_OK, WAIT_OBJECT_0, WAIT_TIMEOUT,
    };
    use windows::Win32::Media::Audio::{
        eConsole, eRender, IAudioCaptureClient, IAudioClient, IAudioRenderClient,
        IMMDeviceEnumerator, MMDeviceEnumerator, AUDCLNT_BUFFERFLAGS_SILENT,
        AUDCLNT_E_DEVICE_INVALIDATED, AUDCLNT_E_SERVICE_NOT_RUNNING, AUDCLNT_SHAREMODE_SHARED,
        AUDCLNT_STREAMFLAGS_LOOPBACK, WAVEFORMATEX, WAVEFORMATEXTENSIBLE, WAVE_FORMAT_PCM,
    };
    use windows::Win32::Media::KernelStreaming::{
        KSDATAFORMAT_SUBTYPE_PCM, WAVE_FORMAT_EXTENSIBLE,
    };
    use windows::Win32::Media::Multimedia::{
        KSDATAFORMAT_SUBTYPE_IEEE_FLOAT, WAVE_FORMAT_IEEE_FLOAT,
    };
    use windows::Win32::Storage::FileSystem::{
        WriteFile, FILE_FLAG_OVERLAPPED, PIPE_ACCESS_OUTBOUND,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_MULTITHREADED,
    };
    use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_TYPE_BYTE, PIPE_WAIT,
    };
    use windows::Win32::System::Threading::{CreateEventW, ResetEvent, WaitForSingleObject};

    const PIPE_OUT_BUFFER_BYTES: u32 = 262_144;
    const PIPE_CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
    const DEVICE_POLL_INTERVAL: Duration = Duration::from_secs(1);
    const DEVICE_REOPEN_INTERVAL: Duration = Duration::from_millis(500);
    const SILENCE_FALLBACK_THRESHOLD: Duration = Duration::from_millis(30);
    const LOOP_SLEEP_INTERVAL: Duration = Duration::from_millis(5);
    const WASAPI_BUFFER_DURATION_HNS: i64 = 1_000_000; // 100 ms

    static PIPE_SEQ: AtomicU64 = AtomicU64::new(1);

    struct SendHandle(usize);

    impl SendHandle {
        fn new(handle: HANDLE) -> Self {
            Self(handle.0 as usize)
        }

        fn as_handle(&self) -> HANDLE {
            HANDLE(self.0 as *mut std::ffi::c_void)
        }
    }

    struct ComGuard {
        should_uninit: bool,
    }

    impl ComGuard {
        fn init_mta() -> Result<Self, WindowsApiError> {
            let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            if hr == S_OK || hr == S_FALSE {
                Ok(Self {
                    should_uninit: true,
                })
            } else if hr == RPC_E_CHANGED_MODE {
                Ok(Self {
                    should_uninit: false,
                })
            } else {
                Err(WindowsApiError::ExecutionFailed(format!(
                    "CoInitializeEx falhou (HRESULT 0x{:08X})",
                    hr.0 as u32
                )))
            }
        }
    }

    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.should_uninit {
                unsafe {
                    CoUninitialize();
                }
            }
        }
    }

    struct CoTaskMemPtr<T>(*mut T);

    impl<T> Drop for CoTaskMemPtr<T> {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    CoTaskMemFree(Some(self.0.cast()));
                }
                self.0 = std::ptr::null_mut();
            }
        }
    }

    struct OwnedHandle(HANDLE);

    impl OwnedHandle {
        fn raw(&self) -> HANDLE {
            self.0
        }
    }

    impl Drop for OwnedHandle {
        fn drop(&mut self) {
            if !self.0.is_invalid() && !self.0.0.is_null() {
                unsafe {
                    let _ = CloseHandle(self.0);
                }
                self.0 = INVALID_HANDLE_VALUE;
            }
        }
    }

    fn pwstr_to_string_and_free(pwstr: PWSTR) -> String {
        if pwstr.0.is_null() {
            return String::new();
        }
        let mut len = 0usize;
        unsafe {
            while *pwstr.0.add(len) != 0 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(pwstr.0, len);
            let out = String::from_utf16_lossy(slice);
            CoTaskMemFree(Some(pwstr.0.cast()));
            out
        }
    }

    unsafe fn parse_wave_format(ptr: *const WAVEFORMATEX) -> Result<ParsedWaveFormat, WindowsApiError> {
        if ptr.is_null() {
            return Err(WindowsApiError::ExecutionFailed(
                "WASAPI retornou ponteiro WAVEFORMATEX nulo.".to_string(),
            ));
        }

        let tag = std::ptr::addr_of!((*ptr).wFormatTag).read_unaligned();
        let channels = std::ptr::addr_of!((*ptr).nChannels).read_unaligned();
        let sample_rate = std::ptr::addr_of!((*ptr).nSamplesPerSec).read_unaligned();
        let bits = std::ptr::addr_of!((*ptr).wBitsPerSample).read_unaligned();
        let cb_size = std::ptr::addr_of!((*ptr).cbSize).read_unaligned();

        if channels == 0 || sample_rate == 0 {
            return Err(WindowsApiError::ExecutionFailed(format!(
                "Formato WASAPI inválido: {sample_rate} Hz / {channels} canais."
            )));
        }

        let sample_format = if u32::from(tag) == WAVE_FORMAT_IEEE_FLOAT && bits == 32 {
            ParsedSampleFormat::F32
        } else if u32::from(tag) == WAVE_FORMAT_PCM {
            match bits {
                16 => ParsedSampleFormat::I16,
                24 => ParsedSampleFormat::I24,
                32 => ParsedSampleFormat::I32,
                _ => {
                    return Err(WindowsApiError::ExecutionFailed(format!(
                        "Profundidade PCM não suportada: {bits} bits."
                    )));
                }
            }
        } else if u32::from(tag) == WAVE_FORMAT_EXTENSIBLE && cb_size >= 22 {
            let ext = ptr as *const WAVEFORMATEXTENSIBLE;
            let subformat = std::ptr::addr_of!((*ext).SubFormat).read_unaligned();
            if subformat == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT && bits == 32 {
                ParsedSampleFormat::F32
            } else if subformat == KSDATAFORMAT_SUBTYPE_PCM {
                match bits {
                    16 => ParsedSampleFormat::I16,
                    24 => ParsedSampleFormat::I24,
                    32 => ParsedSampleFormat::I32,
                    _ => {
                        return Err(WindowsApiError::ExecutionFailed(format!(
                            "Profundidade PCM extensível não suportada: {bits} bits."
                        )));
                    }
                }
            } else {
                return Err(WindowsApiError::ExecutionFailed(format!(
                    "Subformato WAVEFORMATEXTENSIBLE não suportado ({bits} bits)."
                )));
            }
        } else {
            return Err(WindowsApiError::ExecutionFailed(format!(
                "Formato de áudio WASAPI não suportado (tag={tag}, bits={bits})."
            )));
        };

        Ok(ParsedWaveFormat {
            sample_rate,
            channels,
            sample_format,
        })
    }

    fn probe_default_render_format() -> Result<ParsedWaveFormat, WindowsApiError> {
        let _com = ComGuard::init_mta()?;
        let enumerator: IMMDeviceEnumerator =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.map_err(|e| {
                WindowsApiError::ExecutionFailed(format!(
                    "Falha ao criar IMMDeviceEnumerator: {e}"
                ))
            })?;
        let device = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }.map_err(
            |e| {
                WindowsApiError::ExecutionFailed(format!(
                    "Nenhum dispositivo de saída de áudio padrão disponível: {e}"
                ))
            },
        )?;
        let audio_client: IAudioClient = unsafe { device.Activate(CLSCTX_ALL, None) }.map_err(
            |e| WindowsApiError::ExecutionFailed(format!("Falha ao ativar IAudioClient: {e}")),
        )?;
        let mix_guard = CoTaskMemPtr(unsafe { audio_client.GetMixFormat() }.map_err(|e| {
            WindowsApiError::ExecutionFailed(format!("Falha ao consultar GetMixFormat: {e}"))
        })?);
        unsafe { parse_wave_format(mix_guard.0) }
    }

    struct SilentRenderHandle {
        audio_client: IAudioClient,
        render_client: IAudioRenderClient,
        buffer_frames: u32,
    }

    impl SilentRenderHandle {
        fn keep_fed(&self) {
            unsafe {
                let Ok(padding) = self.audio_client.GetCurrentPadding() else {
                    return;
                };
                let avail = self.buffer_frames.saturating_sub(padding);
                if avail == 0 {
                    return;
                }
                if self.render_client.GetBuffer(avail).is_ok() {
                    let _ = self
                        .render_client
                        .ReleaseBuffer(avail, AUDCLNT_BUFFERFLAGS_SILENT.0 as u32);
                }
            }
        }
    }

    impl Drop for SilentRenderHandle {
        fn drop(&mut self) {
            unsafe {
                let _ = self.audio_client.Stop();
            }
        }
    }

    struct WasapiSession {
        device_id: String,
        fmt: ParsedWaveFormat,
        audio_client: IAudioClient,
        capture_client: IAudioCaptureClient,
        silent_render: Option<SilentRenderHandle>,
    }

    impl Drop for WasapiSession {
        fn drop(&mut self) {
            self.silent_render.take();
            unsafe {
                let _ = self.audio_client.Stop();
            }
        }
    }

    fn get_default_render_device_id(enumerator: &IMMDeviceEnumerator) -> Option<String> {
        let device = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }.ok()?;
        let pwstr = unsafe { device.GetId() }.ok()?;
        Some(pwstr_to_string_and_free(pwstr))
    }

    fn open_wasapi_session(enumerator: &IMMDeviceEnumerator) -> Result<WasapiSession, WindowsApiError> {
        let device = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }.map_err(
            |e| WindowsApiError::ExecutionFailed(format!("Falha ao obter endpoint de saída: {e}")),
        )?;
        let device_id = unsafe { device.GetId() }
            .map(pwstr_to_string_and_free)
            .unwrap_or_default();

        let audio_client: IAudioClient = unsafe { device.Activate(CLSCTX_ALL, None) }.map_err(
            |e| WindowsApiError::ExecutionFailed(format!("Falha ao ativar loopback: {e}")),
        )?;
        let mix_guard = CoTaskMemPtr(unsafe { audio_client.GetMixFormat() }.map_err(|e| {
            WindowsApiError::ExecutionFailed(format!("Falha em GetMixFormat: {e}"))
        })?);
        let fmt = unsafe { parse_wave_format(mix_guard.0)? };

        unsafe {
            audio_client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK,
                WASAPI_BUFFER_DURATION_HNS,
                0,
                mix_guard.0,
                None,
            )
        }
        .map_err(|e| {
            WindowsApiError::ExecutionFailed(format!("Falha em IAudioClient::Initialize: {e}"))
        })?;

        let capture_client: IAudioCaptureClient = unsafe { audio_client.GetService() }.map_err(
            |e| WindowsApiError::ExecutionFailed(format!("Falha ao obter IAudioCaptureClient: {e}")),
        )?;

        unsafe { audio_client.Start() }.map_err(|e| {
            WindowsApiError::ExecutionFailed(format!("Falha em IAudioClient::Start: {e}"))
        })?;

        // Mantém o mixer WASAPI produzindo pacotes mesmo em silêncio absoluto (best-effort)
        let silent_render = unsafe {
            (|| -> Option<SilentRenderHandle> {
                let render_audio: IAudioClient = device.Activate(CLSCTX_ALL, None).ok()?;
                render_audio
                    .Initialize(
                        AUDCLNT_SHAREMODE_SHARED,
                        0,
                        WASAPI_BUFFER_DURATION_HNS,
                        0,
                        mix_guard.0,
                        None,
                    )
                    .ok()?;
                let buffer_frames = render_audio.GetBufferSize().ok()?;
                let render_client: IAudioRenderClient = render_audio.GetService().ok()?;
                if buffer_frames > 0 {
                    let _ = render_client.GetBuffer(buffer_frames).ok()?;
                    render_client
                        .ReleaseBuffer(buffer_frames, AUDCLNT_BUFFERFLAGS_SILENT.0 as u32)
                        .ok()?;
                }
                render_audio.Start().ok()?;
                Some(SilentRenderHandle {
                    audio_client: render_audio,
                    render_client,
                    buffer_frames,
                })
            })()
        };

        // Drena eventuais pacotes antigos antes de iniciar o stream ao FFmpeg
        unsafe {
            while let Ok(packet_frames) = capture_client.GetNextPacketSize() {
                if packet_frames == 0 {
                    break;
                }
                let mut data_ptr = std::ptr::null_mut();
                let mut frames_read = 0u32;
                let mut flags = 0u32;
                if capture_client
                    .GetBuffer(&mut data_ptr, &mut frames_read, &mut flags, None, None)
                    .is_ok()
                {
                    let _ = capture_client.ReleaseBuffer(frames_read);
                } else {
                    break;
                }
            }
        }

        Ok(WasapiSession {
            device_id,
            fmt,
            audio_client,
            capture_client,
            silent_render,
        })
    }

    fn connect_pipe_cancelable(
        pipe: HANDLE,
        event: HANDLE,
        keep_running: &AtomicBool,
    ) -> bool {
        let _ = unsafe { ResetEvent(event) };
        let mut ov = OVERLAPPED::default();
        ov.hEvent = event;

        let res = unsafe { ConnectNamedPipe(pipe, Some(&mut ov)) };
        if res.is_ok() {
            return true;
        }
        let err = res.unwrap_err();
        if err.code() == ERROR_PIPE_CONNECTED.to_hresult() {
            return true;
        }
        if err.code() != ERROR_IO_PENDING.to_hresult() {
            return false;
        }

        let deadline = Instant::now() + PIPE_CONNECT_TIMEOUT;
        while keep_running.load(Ordering::SeqCst) && Instant::now() < deadline {
            let wait = unsafe { WaitForSingleObject(event, 25) };
            if wait == WAIT_OBJECT_0 {
                let mut dummy = 0u32;
                return unsafe { GetOverlappedResult(pipe, &ov, &mut dummy, false) }.is_ok();
            }
            if wait != WAIT_TIMEOUT {
                break;
            }
        }

        unsafe {
            let _ = CancelIoEx(pipe, Some(&ov));
        }
        false
    }

    fn write_pipe_cancelable(
        pipe: HANDLE,
        event: HANDLE,
        bytes: &[u8],
        keep_running: &AtomicBool,
    ) -> bool {
        let mut offset = 0usize;
        while offset < bytes.len() && keep_running.load(Ordering::SeqCst) {
            let _ = unsafe { ResetEvent(event) };
            let mut ov = OVERLAPPED::default();
            ov.hEvent = event;

            let mut written = 0u32;
            let res = unsafe { WriteFile(pipe, Some(&bytes[offset..]), None, Some(&mut ov)) };
            match res {
                Ok(()) => {
                    if unsafe { GetOverlappedResult(pipe, &ov, &mut written, false) }.is_err() {
                        return false;
                    }
                }
                Err(err) if err.code() == ERROR_IO_PENDING.to_hresult() => {
                    loop {
                        let wait = unsafe { WaitForSingleObject(event, 25) };
                        if wait == WAIT_OBJECT_0 {
                            if unsafe { GetOverlappedResult(pipe, &ov, &mut written, false) }
                                .is_err()
                            {
                                return false;
                            }
                            break;
                        }
                        if wait == WAIT_TIMEOUT {
                            if !keep_running.load(Ordering::SeqCst) {
                                unsafe {
                                    let _ = CancelIoEx(pipe, Some(&ov));
                                }
                                return false;
                            }
                            continue;
                        }
                        unsafe {
                            let _ = CancelIoEx(pipe, Some(&ov));
                        }
                        return false;
                    }
                }
                Err(_) => return false,
            }

            if written == 0 {
                return false;
            }
            offset += written as usize;
        }
        offset == bytes.len()
    }

    fn is_device_lost(code: windows::core::HRESULT) -> bool {
        code == AUDCLNT_E_DEVICE_INVALIDATED || code == AUDCLNT_E_SERVICE_NOT_RUNNING
    }

    fn run_loopback_worker(
        pipe_send: SendHandle,
        pipe_sample_rate: u32,
        keep_running: Arc<AtomicBool>,
    ) {
        let pipe = OwnedHandle(pipe_send.as_handle());
        let Ok(event_raw) = (unsafe { CreateEventW(None, true, false, None) }) else {
            return;
        };
        let event = OwnedHandle(event_raw);

        if !connect_pipe_cancelable(pipe.raw(), event.raw(), &keep_running) {
            unsafe {
                let _ = DisconnectNamedPipe(pipe.raw());
            }
            return;
        }

        let Ok(_com) = ComGuard::init_mta() else {
            unsafe {
                let _ = DisconnectNamedPipe(pipe.raw());
            }
            return;
        };

        let enumerator: Option<IMMDeviceEnumerator> =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.ok();

        let mut session = enumerator
            .as_ref()
            .and_then(|en| open_wasapi_session(en).ok());

        let stream_start = Instant::now();
        let mut frames_sent: u64 = 0;
        let mut last_packet_at = Instant::now();
        let mut last_device_check = Instant::now();
        let mut last_reopen_attempt = Instant::now();

        let mut raw_stereo_buf: Vec<f32> = Vec::with_capacity(4096);
        let mut out_stereo_buf: Vec<f32> = Vec::with_capacity(4096);
        let mut byte_buf: Vec<u8> = Vec::with_capacity(16384);
        let silence_chunk_frames = (pipe_sample_rate as usize / 20).max(240);
        let silence_bytes = vec![0u8; silence_chunk_frames * usize::from(OUTPUT_CHANNELS) * 4];

        let mut pipe_alive = true;

        while keep_running.load(Ordering::SeqCst) && pipe_alive {
            if let Some(active) = session.as_ref() {
                if let Some(silent) = active.silent_render.as_ref() {
                    silent.keep_fed();
                }

                let mut lost = false;
                loop {
                    if !keep_running.load(Ordering::SeqCst) {
                        break;
                    }
                    let packet_frames = match unsafe { active.capture_client.GetNextPacketSize() } {
                        Ok(n) => n,
                        Err(e) => {
                            if is_device_lost(e.code()) {
                                lost = true;
                            }
                            break;
                        }
                    };
                    if packet_frames == 0 {
                        break;
                    }

                    let mut data_ptr = std::ptr::null_mut();
                    let mut frames_read = 0u32;
                    let mut flags = 0u32;
                    match unsafe {
                        active.capture_client.GetBuffer(
                            &mut data_ptr,
                            &mut frames_read,
                            &mut flags,
                            None,
                            None,
                        )
                    } {
                        Ok(()) => {
                            raw_stereo_buf.clear();
                            let silent_flag = (flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0;
                            if silent_flag || data_ptr.is_null() {
                                raw_stereo_buf.resize(frames_read as usize * 2, 0.0);
                            } else {
                                let byte_len = frames_read as usize
                                    * usize::from(active.fmt.channels)
                                    * active.fmt.sample_format.bytes_per_sample();
                                let slice =
                                    unsafe { std::slice::from_raw_parts(data_ptr, byte_len) };
                                convert_mix_samples_to_stereo_f32(
                                    slice,
                                    frames_read as usize,
                                    &active.fmt,
                                    &mut raw_stereo_buf,
                                );
                            }
                            let _ = unsafe { active.capture_client.ReleaseBuffer(frames_read) };

                            out_stereo_buf.clear();
                            resample_stereo_linear(
                                &raw_stereo_buf,
                                active.fmt.sample_rate,
                                pipe_sample_rate,
                                &mut out_stereo_buf,
                            );

                            if !out_stereo_buf.is_empty() {
                                byte_buf.clear();
                                byte_buf.reserve(out_stereo_buf.len() * 4);
                                for sample in &out_stereo_buf {
                                    byte_buf.extend_from_slice(&sample.to_le_bytes());
                                }
                                if !write_pipe_cancelable(
                                    pipe.raw(),
                                    event.raw(),
                                    &byte_buf,
                                    &keep_running,
                                ) {
                                    pipe_alive = false;
                                    break;
                                }
                                frames_sent = frames_sent
                                    .saturating_add((out_stereo_buf.len() / 2) as u64);
                                last_packet_at = Instant::now();
                            }
                        }
                        Err(e) => {
                            if is_device_lost(e.code()) {
                                lost = true;
                            }
                            break;
                        }
                    }
                }

                if lost {
                    session = None;
                    last_reopen_attempt = Instant::now();
                } else if pipe_alive && last_device_check.elapsed() >= DEVICE_POLL_INTERVAL {
                    last_device_check = Instant::now();
                    if let Some(en) = enumerator.as_ref() {
                        if let Some(current_id) = get_default_render_device_id(en) {
                            if !active.device_id.is_empty() && current_id != active.device_id {
                                session = None;
                                if let Ok(new_session) = open_wasapi_session(en) {
                                    session = Some(new_session);
                                }
                                last_reopen_attempt = Instant::now();
                            }
                        }
                    }
                }
            } else if last_reopen_attempt.elapsed() >= DEVICE_REOPEN_INTERVAL {
                last_reopen_attempt = Instant::now();
                if let Some(en) = enumerator.as_ref() {
                    if let Ok(new_session) = open_wasapi_session(en) {
                        session = Some(new_session);
                    }
                }
            }

            if pipe_alive
                && keep_running.load(Ordering::SeqCst)
                && last_packet_at.elapsed() >= SILENCE_FALLBACK_THRESHOLD
            {
                let expected_frames =
                    (stream_start.elapsed().as_secs_f64() * pipe_sample_rate as f64) as u64;
                while expected_frames > frames_sent
                    && keep_running.load(Ordering::SeqCst)
                    && pipe_alive
                {
                    let remaining = (expected_frames - frames_sent) as usize;
                    let chunk_frames = remaining.min(silence_chunk_frames);
                    let chunk_bytes = chunk_frames * usize::from(OUTPUT_CHANNELS) * 4;
                    if !write_pipe_cancelable(
                        pipe.raw(),
                        event.raw(),
                        &silence_bytes[..chunk_bytes],
                        &keep_running,
                    ) {
                        pipe_alive = false;
                        break;
                    }
                    frames_sent = frames_sent.saturating_add(chunk_frames as u64);
                }
            }

            if pipe_alive && keep_running.load(Ordering::SeqCst) {
                std::thread::sleep(LOOP_SLEEP_INTERVAL);
            }
        }

        drop(session);
        unsafe {
            let _ = DisconnectNamedPipe(pipe.raw());
        }
    }

    pub struct AudioLoopbackPipe {
        info: AudioLoopbackInfo,
        keep_running: Arc<AtomicBool>,
        worker: Option<JoinHandle<()>>,
    }

    impl AudioLoopbackPipe {
        pub fn start() -> Result<Self, WindowsApiError> {
            let probed = probe_default_render_format()?;
            let seq = PIPE_SEQ.fetch_add(1, Ordering::Relaxed);
            let pipe_path = format!(r"\\.\pipe\counterrush_audio_{}_{}", std::process::id(), seq);

            let wide_name: Vec<u16> = OsStr::new(&pipe_path)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();

            let pipe_handle = unsafe {
                CreateNamedPipeW(
                    PCWSTR::from_raw(wide_name.as_ptr()),
                    PIPE_ACCESS_OUTBOUND | FILE_FLAG_OVERLAPPED,
                    PIPE_TYPE_BYTE | PIPE_WAIT,
                    1,
                    PIPE_OUT_BUFFER_BYTES,
                    0,
                    0,
                    None,
                )
            };

            if pipe_handle == INVALID_HANDLE_VALUE || pipe_handle.0.is_null() {
                return Err(WindowsApiError::ExecutionFailed(format!(
                    "CreateNamedPipeW falhou para '{pipe_path}'."
                )));
            }

            let pipe_send = SendHandle::new(pipe_handle);
            let keep_running = Arc::new(AtomicBool::new(true));
            let keep_ref = Arc::clone(&keep_running);
            let sample_rate = probed.sample_rate;

            let worker = std::thread::Builder::new()
                .name("counterrush-wasapi-loopback".into())
                .spawn(move || {
                    run_loopback_worker(pipe_send, sample_rate, keep_ref);
                })
                .map_err(|e| {
                    unsafe {
                        let _ = CloseHandle(pipe_handle);
                    }
                    WindowsApiError::ExecutionFailed(format!(
                        "Falha ao iniciar thread WASAPI loopback: {e}"
                    ))
                })?;

            Ok(Self {
                info: AudioLoopbackInfo {
                    pipe_path,
                    sample_rate,
                    channels: OUTPUT_CHANNELS,
                },
                keep_running,
                worker: Some(worker),
            })
        }

        pub fn info(&self) -> &AudioLoopbackInfo {
            &self.info
        }

        pub fn pipe_path(&self) -> &str {
            &self.info.pipe_path
        }

        pub fn sample_rate(&self) -> u32 {
            self.info.sample_rate
        }

        pub fn channels(&self) -> u16 {
            self.info.channels
        }

        pub fn stop(&mut self) {
            self.keep_running.store(false, Ordering::SeqCst);
            if let Some(handle) = self.worker.take() {
                let _ = handle.join();
            }
        }
    }

    impl Drop for AudioLoopbackPipe {
        fn drop(&mut self) {
            self.stop();
        }
    }
}

#[cfg(not(windows))]
mod win32_impl {
    use super::*;

    pub struct AudioLoopbackPipe {
        info: AudioLoopbackInfo,
    }

    impl AudioLoopbackPipe {
        pub fn start() -> Result<Self, WindowsApiError> {
            Err(WindowsApiError::ExecutionFailed(
                "Captura WASAPI loopback disponível apenas no Windows.".to_string(),
            ))
        }

        pub fn info(&self) -> &AudioLoopbackInfo {
            &self.info
        }

        pub fn pipe_path(&self) -> &str {
            &self.info.pipe_path
        }

        pub fn sample_rate(&self) -> u32 {
            self.info.sample_rate
        }

        pub fn channels(&self) -> u16 {
            self.info.channels
        }

        pub fn stop(&mut self) {}
    }
}

pub use win32_impl::AudioLoopbackPipe;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_convert_f32_i16_i24_i32_stereo() {
        let mut out = Vec::new();

        let mut f32_bytes = Vec::new();
        f32_bytes.extend_from_slice(&0.5f32.to_le_bytes());
        f32_bytes.extend_from_slice(&f32::NAN.to_le_bytes());
        let fmt_f32 = ParsedWaveFormat {
            sample_rate: 48_000,
            channels: 2,
            sample_format: ParsedSampleFormat::F32,
        };
        convert_mix_samples_to_stereo_f32(&f32_bytes, 1, &fmt_f32, &mut out);
        assert_eq!(out.len(), 2);
        assert!((out[0] - 0.5).abs() < 1e-6);
        assert_eq!(out[1], 0.0);

        out.clear();
        let mut i16_bytes = Vec::new();
        i16_bytes.extend_from_slice(&16_384i16.to_le_bytes());
        i16_bytes.extend_from_slice(&(-16_384i16).to_le_bytes());
        let fmt_i16 = ParsedWaveFormat {
            sample_rate: 48_000,
            channels: 2,
            sample_format: ParsedSampleFormat::I16,
        };
        convert_mix_samples_to_stereo_f32(&i16_bytes, 1, &fmt_i16, &mut out);
        assert!((out[0] - 0.5).abs() < 1e-4);
        assert!((out[1] + 0.5).abs() < 1e-4);

        out.clear();
        // +0.5 em 24-bit = 0x400000, -0.5 em 24-bit = 0xC00000
        let i24_bytes = [0x00, 0x00, 0x40, 0x00, 0x00, 0xC0];
        let fmt_i24 = ParsedWaveFormat {
            sample_rate: 48_000,
            channels: 2,
            sample_format: ParsedSampleFormat::I24,
        };
        convert_mix_samples_to_stereo_f32(&i24_bytes, 1, &fmt_i24, &mut out);
        assert!((out[0] - 0.5).abs() < 1e-5);
        assert!((out[1] + 0.5).abs() < 1e-5);

        out.clear();
        let mut i32_bytes = Vec::new();
        i32_bytes.extend_from_slice(&1_073_741_824i32.to_le_bytes());
        i32_bytes.extend_from_slice(&(-1_073_741_824i32).to_le_bytes());
        let fmt_i32 = ParsedWaveFormat {
            sample_rate: 48_000,
            channels: 2,
            sample_format: ParsedSampleFormat::I32,
        };
        convert_mix_samples_to_stereo_f32(&i32_bytes, 1, &fmt_i32, &mut out);
        assert!((out[0] - 0.5).abs() < 1e-6);
        assert!((out[1] + 0.5).abs() < 1e-6);
    }

    #[test]
    fn test_convert_mono_and_surround_downmix_clamp() {
        let mut out = Vec::new();
        let mono_bytes = 0.25f32.to_le_bytes();
        let fmt_mono = ParsedWaveFormat {
            sample_rate: 48_000,
            channels: 1,
            sample_format: ParsedSampleFormat::F32,
        };
        convert_mix_samples_to_stereo_f32(&mono_bytes, 1, &fmt_mono, &mut out);
        assert_eq!(out, vec![0.25, 0.25]);

        out.clear();
        // 7.1 (8 canais): FL, FR, FC, LFE, BL, BR, SL, SR
        let surround = [0.8f32, -0.8, 0.6, 0.9, 0.5, -0.5, 0.4, -0.4];
        let mut s_bytes = Vec::new();
        for s in surround {
            s_bytes.extend_from_slice(&s.to_le_bytes());
        }
        let fmt_71 = ParsedWaveFormat {
            sample_rate: 48_000,
            channels: 8,
            sample_format: ParsedSampleFormat::F32,
        };
        convert_mix_samples_to_stereo_f32(&s_bytes, 1, &fmt_71, &mut out);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0], 1.0); // clamp superior
        assert!(out[1] >= -1.0 && out[1] <= 0.0);
    }

    #[test]
    fn test_resample_stereo_linear_identity_and_44100_to_48000() {
        let src = vec![0.0f32, 1.0, 0.5, -0.5, 1.0, 0.0, -1.0, 0.25];
        let mut out = Vec::new();
        resample_stereo_linear(&src, 48_000, 48_000, &mut out);
        assert_eq!(out, src);

        out.clear();
        let src_441 = vec![0.0f32; 441 * 2];
        resample_stereo_linear(&src_441, 44_100, 48_000, &mut out);
        assert_eq!(out.len() / 2, 480);
    }

    #[cfg(windows)]
    #[test]
    fn test_wasapi_loopback_pipe_streams_and_stops_cleanly() {
        use std::io::Read;
        use std::time::{Duration, Instant};

        let mut pipe = match AudioLoopbackPipe::start() {
            Ok(p) => p,
            Err(_) => return, // Ambiente sem dispositivo de áudio padrão
        };
        assert_eq!(pipe.channels(), 2);
        assert!(pipe.sample_rate() > 0);
        assert!(pipe.pipe_path().starts_with(r"\\.\pipe\counterrush_audio_"));

        let started = Instant::now();
        let mut reader = std::fs::File::open(pipe.pipe_path()).expect("Deveria abrir Named Pipe");
        let mut buf = vec![0u8; 16 * 1024];
        reader
            .read_exact(&mut buf)
            .expect("Deveria ler 16 KB PCM f32le do pipe");
        assert!(
            started.elapsed() < Duration::from_millis(1500),
            "Leitura de áudio demorou demais: {:?}",
            started.elapsed()
        );

        for chunk in buf.chunks_exact(4) {
            let sample = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            assert!(sample.is_finite(), "Amostra não-finita detectada: {sample}");
        }

        drop(reader);
        let stop_start = Instant::now();
        pipe.stop();
        assert!(
            stop_start.elapsed() < Duration::from_secs(1),
            "pipe.stop() demorou demais: {:?}",
            stop_start.elapsed()
        );
    }
}
