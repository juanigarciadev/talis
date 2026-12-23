//! Desktop Duplication -> hardware H.264 -> a ring in memory. The picture never goes through the CPU.

use std::{
    sync::Mutex,
    collections::VecDeque,
    mem::ManuallyDrop,
    path::PathBuf,
    sync::{Arc, mpsc::Receiver},
    time::{Duration, Instant},
};

use talis_shared::log;
use windows::core::{GUID, Interface, Result};
use windows::Win32::{
    Foundation::*,
    Graphics::{Direct3D::*, Direct3D10::ID3D10Multithread, Direct3D11::*, Dxgi::Common::*, Dxgi::*},
    Media::MediaFoundation::*,
    System::{Com::*, Variant::VARIANT},
};

use crate::audio::{self, Heard, SECOND, Source};
use crate::config::{self, Config};
use crate::pointer;
use crate::save;


#[derive(Clone)]
pub struct Packet {
    pub data: Arc<[u8]>,
    pub time: i64,
    pub key: bool,
}

/// Media Foundation objects may be used from any thread of the multithreaded apartment.
struct Shared<T>(T);
unsafe impl<T> Send for Shared<T> {}

/// What the program asks the recorder for.
pub enum Command {
    /// The last seconds, to a file.
    Save(PathBuf, u32),
    Record(PathBuf),
    /// Holds the recording, or goes on with it.
    Pause(bool),
    Stop,
}

/// A recording going to disk as it happens. Dropping it closes the file, whatever ended it.
struct Recording {
    path: PathBuf,
    heard: Vec<(Source, Heard)>,
    /// Made with the first whole picture.
    writer: Option<save::Writer>,
    /// Where the file starts, on the clock.
    start: i64,
    /// The last picture, waiting to know how long it lasts.
    pending: Option<Packet>,
    sound_to: i64,
    asked: i64,
    paused: bool,
    /// Where the file was left at a pause, on the clock, until a picture after it joins on.
    cut: Option<i64>,
    failed: Option<windows::core::Error>,
}

impl Recording {
    fn sounds(&self, from: i64) -> Vec<save::Sound> {
        let volume = config::current().mic_volume;
        self.heard
            .iter()
            .map(|(source, ring)| {
                // A second before too, so that pieces join as they would in one go.
                let chunks = ring.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|c| c.time >= from - SECOND).cloned().collect();
                save::Sound { name: name_of(*source), chunks, volume: if *source == Source::Mic { volume } else { 100 } }
            })
            .collect()
    }

    /// Takes the pictures that are new; `format` is asked for once.
    fn pictures(&mut self, ring: &VecDeque<Packet>, format: impl Fn() -> Result<IMFMediaType>) -> Result<()> {
        if self.paused {
            return Ok(());
        }
        let after = self.pending.as_ref().map_or(self.asked, |p| p.time);
        let mut next = ring.partition_point(|p| p.time <= after);
        while let Some(packet) = ring.get(next) {
            next += 1;
            if self.writer.is_none() {
                if !packet.key {
                    continue;
                }
                let names: Vec<_> = self.heard.iter().map(|h| name_of(h.0)).collect();
                self.writer = Some(save::Writer::new(&self.path, &format()?, &names)?);
                (self.start, self.sound_to, self.cut) = (packet.time, packet.time, None);
            }
            // Back from a pause: from a whole picture, and the file's clock skips what was held.
            if let Some(cut) = self.cut {
                if !packet.key {
                    continue;
                }
                self.start += packet.time - cut;
                (self.sound_to, self.cut) = (packet.time, None);
            }
            if let (Some(writer), Some(last)) = (&self.writer, self.pending.replace(packet.clone())) {
                writer.video(&last, last.time - self.start, packet.time - last.time)?;
            }
        }
        Ok(())
    }

    /// The file ends here for now, with the last picture shown for `frame`.
    fn pause(&mut self, frame: i64) -> Result<()> {
        self.paused = true;
        if let (Some(writer), Some(last)) = (&self.writer, self.pending.take()) {
            writer.video(&last, last.time - self.start, frame)?;
            self.cut = Some(last.time + frame);
        }
        Ok(())
    }

    fn resume(&mut self, now: i64) -> Result<()> {
        // What is still to be written of the sound before the pause.
        if let Some(cut) = self.cut {
            self.sound(cut)?;
        }
        (self.paused, self.asked) = (false, now);
        Ok(())
    }

    /// Writes the sound up to `to`.
    fn sound(&mut self, to: i64) -> Result<()> {
        // Nothing of a pause is heard.
        let to = self.cut.map_or(to, |cut| to.min(cut));
        if let Some(writer) = &self.writer
            && to > self.sound_to
        {
            // Whole milliseconds, so that samples do not drift from one piece to the next.
            let to = self.sound_to + (to - self.sound_to) / (SECOND / 1000) * (SECOND / 1000);
            writer.sound(&self.sounds(self.sound_to), self.start, self.sound_to, to)?;
            self.sound_to = to;
        }
        Ok(())
    }

    fn close(&mut self) -> Result<()> {
        let Some(last) = self.pending.take() else {
            // Stopped while paused: the pictures are all in.
            let cut = self.cut.ok_or(E_FAIL)?;
            self.sound(cut)?;
            return self.writer.take().ok_or(E_FAIL)?.finish();
        };
        let end = audio::now().max(last.time + 1);
        self.sound(end)?;
        let writer = self.writer.take().ok_or(E_FAIL)?;
        writer.video(&last, last.time - self.start, end - last.time)?;
        writer.finish()
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        let closed = self.close();
        let result = match self.failed.take() {
            Some(e) => Err(e),
            None => closed.map(|()| self.path.clone()),
        };
        crate::recorded(result);
    }
}

fn name_of(source: Source) -> &'static str {
    match source {
        Source::Pc => "pc",
        Source::Voice => "voice",
        Source::Mic => "mic",
    }
}

/// Drops whole groups from the front while what remains still covers `keep`.
fn trim(ring: &mut VecDeque<Packet>, keep: i64) {
    let Some(newest) = ring.back().map(|p| p.time) else { return };
    while let Some(next) = ring.iter().skip(1).position(|p| p.key).map(|i| i + 1) {
        if newest - ring[next].time < keep {
            break;
        }
        ring.drain(..next);
    }
}

pub use talis_shared::screens::Screen;

unsafe fn outputs() -> Result<Vec<(IDXGIAdapter1, IDXGIOutput1, DXGI_OUTPUT_DESC)>> {
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        let mut found = Vec::new();
        let mut a = 0;
        while let Ok(adapter) = factory.EnumAdapters1(a) {
            let mut o = 0;
            while let Ok(output) = adapter.EnumOutputs(o) {
                let desc = output.GetDesc()?;
                if desc.AttachedToDesktop.as_bool() {
                    found.push((adapter.clone(), output.cast()?, desc));
                }
                o += 1;
            }
            a += 1;
        }
        Ok(found)
    }
}

fn screen(desc: &DXGI_OUTPUT_DESC) -> Screen {
    let at = desc.DesktopCoordinates;
    let length = desc.DeviceName.iter().position(|&c| c == 0).unwrap_or(desc.DeviceName.len());
    Screen { name: String::from_utf16_lossy(&desc.DeviceName[..length]), title: String::new(), width: (at.right - at.left) as u32, height: (at.bottom - at.top) as u32, main: at.left == 0 && at.top == 0 }
}

pub fn screens() -> Vec<Screen> {
    unsafe {
        let mut found: Vec<Screen> = outputs().map(|all| all.iter().map(|o| screen(&o.2)).collect()).unwrap_or_default();
        for (name, title) in talis_shared::screens::titles() {
            if let Some(screen) = found.iter_mut().find(|s| s.name == name) {
                screen.title = title;
            }
        }
        found
    }
}

/// Tries an encoder on another card, once: of two cards, not both have to be able to.
unsafe fn compresses(adapter: &IDXGIAdapter1, card: LUID) -> bool {
    static KNOWN: Mutex<Vec<(u32, i32, bool)>> = Mutex::new(Vec::new());
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(&(_, _, able)) = known.iter().find(|k| (k.0, k.1) == (card.LowPart, card.HighPart)) {
        return able;
    }
    let able = unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_FULL).is_ok() && device(adapter).and_then(|(device, _)| encoder(adapter, &device, 1280, 720, &config::current())).is_ok()
    };
    known.push((card.LowPart, card.HighPart, able));
    able
}

/// Carries frames to the card that compresses them, when the monitor hangs from one that cannot: through
/// memory, already small and in NV12, which is a quarter of what the desktop weighs.
struct Bridge {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    /// Where the other card leaves a frame for the processor to read.
    staging: ID3D11Texture2D,
    pool: Vec<ID3D11Texture2D>,
}

impl Bridge {
    unsafe fn new(adapter: &IDXGIAdapter1, from: &ID3D11Device, width: u32, height: u32) -> Result<Bridge> {
        unsafe {
            let (device, context) = device(adapter)?;
            let desc = D3D11_TEXTURE2D_DESC {
                Width: width,
                Height: height,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_NV12,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_STAGING,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                ..Default::default()
            };
            let mut staging = None;
            from.CreateTexture2D(&desc, None, Some(&mut staging))?;
            let pool = (0..8).map(|_| texture(&device, width, height, DXGI_FORMAT_NV12, 0)).collect::<Result<Vec<_>>>()?;
            Ok(Bridge { device, context, staging: staging.ok_or(E_FAIL)?, pool })
        }
    }

    unsafe fn carry(&self, from: &ID3D11DeviceContext, frame: &ID3D11Texture2D, slot: usize) -> Result<&ID3D11Texture2D> {
        unsafe {
            from.CopyResource(&self.staging, frame);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            from.Map(&self.staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            let to = &self.pool[slot % self.pool.len()];
            self.context.UpdateSubresource(to, 0, None, mapped.pData, mapped.RowPitch, 0);
            from.Unmap(&self.staging, 0);
            Ok(to)
        }
    }
}

unsafe fn device(adapter: &IDXGIAdapter1) -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    unsafe {
        let (mut device, mut context) = (None, None);
        D3D11CreateDevice(
            adapter,
            D3D_DRIVER_TYPE_UNKNOWN,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )?;
        let (device, context) = (device.ok_or(E_FAIL)?, context.ok_or(E_FAIL)?);
        let _ = device.cast::<ID3D10Multithread>()?.SetMultithreadProtected(true);
        Ok((device, context))
    }
}

/// The chosen monitors that are there, or the main one when none was chosen or none of them is.
unsafe fn chosen(names: &[&str]) -> Result<Vec<(IDXGIAdapter1, IDXGIOutput1)>> {
    unsafe {
        let mut all = outputs()?;
        let there = all.iter().any(|o| names.contains(&screen(&o.2).name.as_str()));
        all.retain(|o| {
            let found = screen(&o.2);
            if there { names.contains(&found.name.as_str()) } else { found.main }
        });
        if all.is_empty() {
            return Err(E_FAIL.into());
        }
        Ok(all.into_iter().map(|(adapter, output, _)| (adapter, output)).collect())
    }
}

/// Where each monitor is, by what Windows calls its output.
pub fn places() -> Vec<(String, config::Place)> {
    unsafe {
        outputs()
            .map(|all| {
                all.iter()
                    .map(|o| {
                        let found = screen(&o.2);
                        (found.name, place(o.2.DesktopCoordinates))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
}

fn place(at: RECT) -> config::Place {
    (at.left, at.top, (at.right - at.left) as u32, (at.bottom - at.top) as u32)
}

/// One of the monitors being recorded, and what brings its picture to where all of them are put together.
struct Feed {
    output: IDXGIOutput1,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    duplication: Option<IDXGIOutputDuplication>,
    first: DXGI_OUTDUPL_DESC,
    at: config::Place,
    /// Its corner in the picture of them all.
    corner: (u32, u32),
    /// Only for a rotated one: what turns it, and the picture already upright.
    turner: Option<(Turner, ID3D11Texture2D)>,
    /// Only for one that hangs from another graphics card: where that card leaves a frame for the processor to
    /// read, and the copy of it on this one.
    carried: Option<(ID3D11Texture2D, ID3D11Texture2D)>,
}

impl Feed {
    unsafe fn new(main: &ID3D11Device, main_context: &ID3D11DeviceContext, main_card: LUID, adapter: &IDXGIAdapter1, output: IDXGIOutput1, (left, top): (i32, i32)) -> Result<Feed> {
        unsafe {
            let at = place(output.GetDesc()?.DesktopCoordinates);
            let card = adapter.GetDesc1()?.AdapterLuid;
            let same = (card.LowPart, card.HighPart) == (main_card.LowPart, main_card.HighPart);
            // A monitor is duplicated by a device of its own card.
            let (device, context) = match same {
                true => (main.clone(), main_context.clone()),
                false => device(adapter)?,
            };
            let duplication = output.DuplicateOutput(&device)?;
            let first = duplication.GetDesc();
            let (width, height) = (at.2, at.3);
            let turn = match first.Rotation {
                DXGI_MODE_ROTATION_ROTATE90 => Some(D3D11_VIDEO_PROCESSOR_ROTATION_90),
                DXGI_MODE_ROTATION_ROTATE180 => Some(D3D11_VIDEO_PROCESSOR_ROTATION_180),
                DXGI_MODE_ROTATION_ROTATE270 => Some(D3D11_VIDEO_PROCESSOR_ROTATION_270),
                _ => None,
            };
            let turner = match turn {
                Some(rotation) => {
                    let upright = texture(main, width, height, DXGI_FORMAT_B8G8R8A8_UNORM, 0)?;
                    Some((Turner::new(main, main_context, &upright, rotation, (width, height))?, upright))
                }
                None => None,
            };
            let carried = match same {
                true => None,
                false => {
                    // The picture as the duplication gives it: not yet turned.
                    let (w, h) = (first.ModeDesc.Width, first.ModeDesc.Height);
                    let desc = D3D11_TEXTURE2D_DESC {
                        Width: w,
                        Height: h,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                        Usage: D3D11_USAGE_STAGING,
                        CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                        ..Default::default()
                    };
                    let mut staging = None;
                    device.CreateTexture2D(&desc, None, Some(&mut staging))?;
                    Some((staging.ok_or(E_FAIL)?, texture(main, w, h, DXGI_FORMAT_B8G8R8A8_UNORM, 0)?))
                }
            };
            let corner = ((at.0 - left) as u32, (at.1 - top) as u32);
            Ok(Feed { output, device, context, duplication: Some(duplication), first, at, corner, turner, carried })
        }
    }

    /// Puts a new picture of its monitor in `all`. Whether there was one.
    unsafe fn take(&mut self, main: &ID3D11DeviceContext, all: &ID3D11Texture2D) -> Result<bool> {
        unsafe {
            let Some(duplication) = &self.duplication else { return Ok(false) };
            let (mut info, mut resource) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
            match duplication.AcquireNextFrame(0, &mut info, &mut resource) {
                Ok(()) => {
                    let new = info.LastPresentTime != 0;
                    if new {
                        let mut desktop: ID3D11Texture2D = resource.ok_or(E_FAIL)?.cast()?;
                        if let Some((staging, here)) = &self.carried {
                            self.context.CopyResource(staging, &desktop);
                            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
                            self.context.Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
                            main.UpdateSubresource(here, 0, None, mapped.pData, mapped.RowPitch, 0);
                            self.context.Unmap(staging, 0);
                            desktop = here.clone();
                        }
                        let seen = match &self.turner {
                            Some((turner, upright)) => {
                                turner.stand(main, &desktop)?;
                                upright
                            }
                            None => &desktop,
                        };
                        main.CopySubresourceRegion(all, 0, self.corner.0, self.corner.1, 0, seen, 0, None);
                    }
                    if duplication.ReleaseFrame().is_err() {
                        self.duplication = None;
                    }
                    Ok(new)
                }
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => Ok(false),
                Err(_) => {
                    self.duplication = None;
                    Ok(false)
                }
            }
        }
    }
}

pub(crate) fn video_type(subtype: GUID, width: u32, height: u32, fps: u32) -> Result<IMFMediaType> {
    unsafe {
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        t.SetGUID(&MF_MT_SUBTYPE, &subtype)?;
        t.SetUINT64(&MF_MT_FRAME_SIZE, (width as u64) << 32 | height as u64)?;
        t.SetUINT64(&MF_MT_FRAME_RATE, (fps as u64) << 32 | 1)?;
        t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
        // What the colors are, so players do not guess and crush the blacks.
        t.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
        t.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
        t.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
        t.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
        Ok(t)
    }
}

/// The hardware H.264 encoder of the adapter that draws the monitor.
unsafe fn encoder(adapter: &IDXGIAdapter1, device: &ID3D11Device, width: u32, height: u32, config: &Config) -> Result<IMFTransform> {
    let (fps, bitrate) = (config.fps, config.bitrate(width, height));
    unsafe {
        let desc = adapter.GetDesc1()?;
        let mut filter = None;
        MFCreateAttributes(&mut filter, 1)?;
        let filter = filter.ok_or(E_FAIL)?;
        let luid = std::slice::from_raw_parts(&desc.AdapterLuid as *const LUID as *const u8, size_of::<LUID>());
        filter.SetBlob(&MFT_ENUM_ADAPTER_LUID, luid)?;
        let input = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: MFVideoFormat_NV12 };
        let wanted = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: MFVideoFormat_H264 };
        let (mut found, mut count) = (std::ptr::null_mut(), 0);
        MFTEnum2(
            MFT_CATEGORY_VIDEO_ENCODER,
            MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_SORTANDFILTER,
            Some(&input),
            Some(&wanted),
            &filter,
            &mut found,
            &mut count,
        )?;
        if count == 0 {
            return Err(MF_E_TOPO_CODEC_NOT_FOUND.into());
        }
        let activate = std::slice::from_raw_parts_mut(found, count as usize);
        let encoder = activate[0].as_ref().ok_or(E_FAIL).map_err(Into::into).and_then(|a| a.ActivateObject::<IMFTransform>());
        activate.iter_mut().for_each(|a| drop(a.take()));
        CoTaskMemFree(Some(found as *const _));
        let encoder = encoder?;

        encoder.GetAttributes()?.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1)?;
        let (mut token, mut manager) = (0, None);
        MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
        let manager = manager.ok_or(E_FAIL)?;
        manager.ResetDevice(device, token)?;
        encoder.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, manager.as_raw() as usize)?;

        let codec: ICodecAPI = encoder.cast()?;
        // Variable rate: simple pictures take less memory than the target.
        codec.SetValue(&CODECAPI_AVEncCommonRateControlMode, &VARIANT::from(eAVEncCommonRateControlMode_PeakConstrainedVBR.0 as u32))?;
        codec.SetValue(&CODECAPI_AVEncCommonMeanBitRate, &VARIANT::from(bitrate))?;
        codec.SetValue(&CODECAPI_AVEncCommonMaxBitRate, &VARIANT::from(bitrate / 2 * 3))?;
        codec.SetValue(&CODECAPI_AVEncMPVGOPSize, &VARIANT::from(fps))?;
        // The least work per frame unless a better picture was chosen. Not every encoder has the setting.
        let _ = codec.SetValue(&CODECAPI_AVEncCommonQualityVsSpeed, &VARIANT::from(if config.careful { 100u32 } else { 0 }));

        let out_type = video_type(MFVideoFormat_H264, width, height, fps)?;
        out_type.SetUINT32(&MF_MT_AVG_BITRATE, bitrate)?;
        out_type.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
        encoder.SetOutputType(0, &out_type, 0)?;
        encoder.SetInputType(0, &video_type(MFVideoFormat_NV12, width, height, fps)?, 0)?;
        Ok(encoder)
    }
}

unsafe fn texture(device: &ID3D11Device, width: u32, height: u32, format: DXGI_FORMAT, misc: u32) -> Result<ID3D11Texture2D> {
    unsafe {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
            MiscFlags: misc,
            ..Default::default()
        };
        let mut texture = None;
        device.CreateTexture2D(&desc, None, Some(&mut texture))?;
        texture.ok_or(E_FAIL.into())
    }
}

/// Turns the picture of a rotated monitor the way it is seen.
// shortcut: needs a graphics card whose video processor rotates, as current ones do
struct Turner {
    context: ID3D11VideoContext,
    processor: ID3D11VideoProcessor,
    /// The picture as it comes from the monitor.
    raw: ID3D11Texture2D,
    input: ID3D11VideoProcessorInputView,
    output: ID3D11VideoProcessorOutputView,
}

impl Turner {
    unsafe fn new(device: &ID3D11Device, context: &ID3D11DeviceContext, upright: &ID3D11Texture2D, rotation: D3D11_VIDEO_PROCESSOR_ROTATION, (width, height): (u32, u32)) -> Result<Turner> {
        unsafe {
            // Half a turn keeps the sides where they are.
            let (from_width, from_height) = if rotation == D3D11_VIDEO_PROCESSOR_ROTATION_180 { (width, height) } else { (height, width) };
            let raw = texture(device, from_width, from_height, DXGI_FORMAT_B8G8R8A8_UNORM, 0)?;
            let video: ID3D11VideoDevice = device.cast()?;
            let context: ID3D11VideoContext = context.cast()?;
            let content = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
                InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
                InputWidth: from_width,
                InputHeight: from_height,
                OutputWidth: width,
                OutputHeight: height,
                Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
                ..Default::default()
            };
            let enumerator = video.CreateVideoProcessorEnumerator(&content)?;
            let processor = video.CreateVideoProcessor(&enumerator, 0)?;
            context.VideoProcessorSetStreamRotation(&processor, 0, true, rotation);
            let (mut input, mut output) = (None, None);
            let desc = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC { ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D, ..Default::default() };
            video.CreateVideoProcessorInputView(&raw, &enumerator, &desc, Some(&mut input))?;
            let desc = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC { ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D, ..Default::default() };
            video.CreateVideoProcessorOutputView(upright, &enumerator, &desc, Some(&mut output))?;
            Ok(Turner { context, processor, raw, input: input.ok_or(E_FAIL)?, output: output.ok_or(E_FAIL)? })
        }
    }

    unsafe fn stand(&self, context: &ID3D11DeviceContext, desktop: &ID3D11Texture2D) -> Result<()> {
        unsafe {
            context.CopyResource(&self.raw, desktop);
            let mut stream = D3D11_VIDEO_PROCESSOR_STREAM { Enable: true.into(), pInputSurface: ManuallyDrop::new(Some(self.input.clone())), ..Default::default() };
            let done = self.context.VideoProcessorBlt(&self.processor, &self.output, 0, std::slice::from_ref(&stream));
            ManuallyDrop::drop(&mut stream.pInputSurface);
            done
        }
    }
}

/// Records until something that cannot be kept going fails, or the monitor changes size.
/// One encoding of the desktop picture: its size, its pace, its encoder and what came out of it. The clips are one;
/// a recording with settings of its own adds another for as long as it lasts.
struct Line {
    video_context: ID3D11VideoContext,
    processor: ID3D11VideoProcessor,
    view: ID3D11VideoProcessorInputView,
    pool: Vec<(ID3D11Texture2D, ID3D11VideoProcessorOutputView)>,
    /// When the monitor's card cannot compress: what carries each picture to the one that does.
    bridge: Option<Bridge>,
    encoder: IMFTransform,
    codec: ICodecAPI,
    events: IMFMediaEventGenerator,
    fps: u32,
    ring: VecDeque<Packet>,
    /// How much of it is kept; 0 for whatever the settings ask for now.
    span: i64,
    fed: usize,
    /// Frames the encoder is waiting for, whether the screen changed, and when one was last sent.
    wanted: u32,
    dirty: bool,
    sent: i64,
    force_key: bool,
}

impl Line {
    #[allow(clippy::too_many_arguments)]
    unsafe fn new(adapter: &IDXGIAdapter1, other: Option<&IDXGIAdapter1>, device: &ID3D11Device, context: &ID3D11DeviceContext, composed: &ID3D11Texture2D, (width, height): (u32, u32), settings: &Config, span: i64) -> Result<Line> {
        unsafe {
            // What is recorded may be smaller than the screen: the video processor scales it.
            let (out_width, out_height) = settings.size(width, height);
            let bridge = match other {
                Some(other) => Some(Bridge::new(other, device, out_width, out_height)?),
                None => None,
            };
            let encoder = match (&bridge, other) {
                (Some(bridge), Some(other)) => encoder(other, &bridge.device, out_width, out_height, settings)?,
                _ => encoder(adapter, device, out_width, out_height, settings)?,
            };
            let codec: ICodecAPI = encoder.cast()?;

            // Color conversion on the GPU: BGRA desktop -> NV12.
            let video: ID3D11VideoDevice = device.cast()?;
            let video_context: ID3D11VideoContext = context.cast()?;
            let content = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
                InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
                InputWidth: width,
                InputHeight: height,
                OutputWidth: out_width,
                OutputHeight: out_height,
                Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
                ..Default::default()
            };
            let enumerator = video.CreateVideoProcessorEnumerator(&content)?;
            let processor = video.CreateVideoProcessor(&enumerator, 0)?;
            // The same colors the file declares: full range RGB in, limited range BT.709 out.
            let colors: ID3D11VideoContext1 = context.cast()?;
            colors.VideoProcessorSetStreamColorSpace1(&processor, 0, DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709);
            colors.VideoProcessorSetOutputColorSpace1(&processor, DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709);
            let mut view = None;
            let in_desc = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC { ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D, ..Default::default() };
            video.CreateVideoProcessorInputView(composed, &enumerator, &in_desc, Some(&mut view))?;
            let view = view.ok_or(E_FAIL)?;
            // shortcut: a fixed round of textures, assumes the encoder never holds 8 frames; track samples if clips show repeats
            let mut pool = Vec::new();
            for _ in 0..8 {
                let t = texture(device, out_width, out_height, DXGI_FORMAT_NV12, 0)?;
                let mut v = None;
                let out_desc = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC { ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D, ..Default::default() };
                video.CreateVideoProcessorOutputView(&t, &enumerator, &out_desc, Some(&mut v))?;
                pool.push((t, v.ok_or(E_FAIL)?));
            }

            let events: IMFMediaEventGenerator = encoder.cast()?;
            encoder.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
            encoder.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
            Ok(Line { video_context, processor, view, pool, bridge, encoder, codec, events, fps: settings.fps, ring: VecDeque::new(), span, fed: 0, wanted: 0, dirty: true, sent: 0, force_key: false })
        }
    }

    unsafe fn take(&mut self) -> Result<()> {
        let span = if self.span == 0 { i64::from(config::current().keep()) * SECOND } else { self.span };
        unsafe { take_events(&self.events, &self.encoder, &mut self.ring, &mut self.wanted, span) }
    }

    /// Where `time` falls on this line's own pace, counted from `epoch`: the loop may tick faster than it.
    fn on_pace(&self, epoch: i64, time: i64) -> i64 {
        // A little over, so that rounding does not put a picture in the one before.
        epoch + (time - epoch + 10) * i64::from(self.fps) / SECOND * SECOND / i64::from(self.fps)
    }

    /// Whether it takes a picture now. A still screen is not compressed again and again: one frame a second keeps
    /// the clip whole.
    fn ready(&self, epoch: i64, time: i64) -> bool {
        let time = self.on_pace(epoch, time);
        self.wanted > 0 && time > self.sent && (self.dirty || time - self.sent >= SECOND)
    }

    unsafe fn feed(&mut self, context: &ID3D11DeviceContext, epoch: i64, time: i64) -> Result<()> {
        let time = self.on_pace(epoch, time);
        unsafe {
            let (nv12, out_view) = &self.pool[self.fed % self.pool.len()];
            let mut stream = D3D11_VIDEO_PROCESSOR_STREAM {
                Enable: true.into(),
                pInputSurface: ManuallyDrop::new(Some(self.view.clone())),
                ..Default::default()
            };
            let blit = self.video_context.VideoProcessorBlt(&self.processor, out_view, 0, std::slice::from_ref(&stream));
            ManuallyDrop::drop(&mut stream.pInputSurface);
            blit?;
            let nv12 = match &self.bridge {
                Some(bridge) => bridge.carry(context, nv12, self.fed)?,
                None => nv12,
            };

            // Keyframes by time, not by count: the ring is cut at them.
            if time / SECOND != self.sent / SECOND || std::mem::take(&mut self.force_key) {
                self.codec.SetValue(&CODECAPI_AVEncVideoForceKeyFrame, &VARIANT::from(1u32))?;
            }
            let sample = MFCreateSample()?;
            sample.AddBuffer(&MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, nv12, 0, false)?)?;
            sample.SetSampleTime(time)?;
            sample.SetSampleDuration(SECOND / i64::from(self.fps))?;
            self.encoder.ProcessInput(0, &sample, 0)?;
        }
        self.fed += 1;
        self.wanted -= 1;
        self.dirty = false;
        self.sent = time;
        Ok(())
    }
}

unsafe fn session(requests: &Receiver<Command>, heard: &[(Source, Heard)]) -> Result<()> {
    unsafe {
        let monitors = chosen(&config::current().monitors())?;
        // The first one's card puts the pictures together and, if it can, compresses them.
        let adapter = monitors[0].0.clone();
        let (device, context) = device(&adapter)?;
        let at = monitors.iter().map(|(_, output)| Ok(place(output.GetDesc()?.DesktopCoordinates))).collect::<Result<Vec<_>>>()?;
        // The rectangle that holds them all: the pointer is placed from its corner.
        let (left, top, width, height) = config::around(&at).ok_or(E_FAIL)?;
        let card = adapter.GetDesc1()?.AdapterLuid;
        let mut feeds = Vec::new();
        for (from, output) in monitors {
            feeds.push(Feed::new(&device, &context, card, &from, output, (left, top))?);
        }
        let settings = config::current();
        let wanted_to_record = settings.recording();
        // The loop goes at the faster of the two paces.
        let tick = settings.fps.max(wanted_to_record.fps);
        // Of two graphics cards the monitor's may not be able to compress: the main one then does it.
        let other = match compresses(&adapter, adapter.GetDesc1()?.AdapterLuid) {
            true => None,
            false => Some(chosen(&[])?.remove(0).0),
        };

        // The latest desktop picture: repeated while nothing changes. Black where no monitor is.
        let last = texture(&device, width, height, DXGI_FORMAT_B8G8R8A8_UNORM, 0)?;
        let black = vec![0u8; (width * height * 4) as usize];
        context.UpdateSubresource(&last, 0, None, black.as_ptr().cast(), width * 4, 0);
        drop(black);
        // The same with the pointer on top, which GDI draws on a small square.
        let composed = texture(&device, width, height, DXGI_FORMAT_B8G8R8A8_UNORM, 0)?;
        let patch = texture(&device, pointer::PATCH, pointer::PATCH, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_RESOURCE_MISC_GDI_COMPATIBLE.0 as u32)?;
        let mut clips = Line::new(&adapter, other.as_ref(), &device, &context, &composed, (width, height), &settings, 0)?;

        let (start, epoch) = (Instant::now(), audio::now());
        let mut slot = 0i64;
        let mut drawn = None;
        let mut recording: Option<Recording> = None;
        // The recording's own encoding, when its settings are not those of the clips.
        let mut own: Option<Line> = None;
        loop {
            slot += 1;
            let due = Duration::from_nanos(slot as u64 * 1_000_000_000 / tick as u64);
            // While the encoder has not asked for the next frame, stay attentive: it asks a moment after
            // its output is taken, and looking only once a frame fed it every other one.
            loop {
                clips.take()?;
                if let Some(line) = &mut own {
                    line.take()?;
                }
                let left = due.saturating_sub(start.elapsed());
                if left.is_zero() {
                    break;
                }
                std::thread::sleep(if clips.wanted == 0 || own.as_ref().is_some_and(|l| l.wanted == 0) { left.min(Duration::from_millis(2)) } else { left });
            }
            // Late by more than a frame: skip slots so timestamps stay on the wall clock.
            slot = slot.max((start.elapsed().as_nanos() * tick as u128 / 1_000_000_000) as i64);
            let time = epoch + slot * SECOND / tick as i64;
            // A recording is not cut short by a change in the settings: that waits for it to end.
            if recording.is_none() && slot % tick as i64 == 0 {
                let now = config::current();
                if !now.records_like(&settings) || !now.recording().records_like(&wanted_to_record) {
                    return Ok(());
                }
            }

            for feed in &mut feeds {
                // Lost on lock screens and full screen switches: ask again, keeping what is in memory.
                if feed.duplication.is_none() && slot % (tick as i64 / 4) == 0 {
                    feed.duplication = feed.output.DuplicateOutput(&feed.device).ok();
                    if let Some(d) = &feed.duplication {
                        let (now, first) = (d.GetDesc(), feed.first);
                        if (now.ModeDesc.Width, now.ModeDesc.Height, now.Rotation) != (first.ModeDesc.Width, first.ModeDesc.Height, first.Rotation) {
                            return Ok(());
                        }
                    }
                }
                if feed.take(&context, &last)? {
                    clips.dirty = true;
                    if let Some(line) = &mut own {
                        line.dirty = true;
                    }
                }
                // A new size needs a new session; this is how a lost output reports it too.
                if slot % tick as i64 == 0 && place(feed.output.GetDesc()?.DesktopCoordinates) != feed.at {
                    return Ok(());
                }
            }

            let shown = config::current().cursor.then(pointer::current).flatten().map(|p| p.from(left, top));
            if shown != drawn {
                clips.dirty = true;
                if let Some(line) = &mut own {
                    line.dirty = true;
                }
            }

            let due_clips = clips.ready(epoch, time);
            let due_own = own.as_ref().is_some_and(|line| line.ready(epoch, time));
            if due_clips || due_own {
                context.CopyResource(&composed, &last);
                if let Some(shown) = shown {
                    // Some cursors cannot be drawn: the frame goes without it.
                    let _ = pointer::draw(&context, &composed, &patch, shown, width, height);
                }
                drawn = shown;
                if due_clips {
                    clips.feed(&context, epoch, time)?;
                }
                if due_own
                    && let Some(line) = &mut own
                    && let Err(e) = line.feed(&context, epoch, time)
                {
                    // The clips go on without it.
                    if let Some(one) = &mut recording {
                        one.failed = Some(e);
                    }
                    (recording, own) = (None, None);
                }
            }

            if let Some(one) = &mut recording {
                let line = own.as_ref().unwrap_or(&clips);
                let done = one
                    .pictures(&line.ring, || line.encoder.GetOutputCurrentType(0))
                    // The sound runs a second behind: what plays now has not all arrived.
                    .and_then(|()| if slot % tick as i64 == 0 { one.sound(audio::now() - SECOND) } else { Ok(()) });
                if let Err(e) = done {
                    one.failed = Some(e);
                    (recording, own) = (None, None);
                }
            }

            match requests.try_recv() {
                // A snapshot goes to another thread, recording continues.
                Ok(Command::Save(path, seconds)) => {
                    let format = Shared(clips.encoder.GetOutputCurrentType(0)?);
                    // Only the length asked for: the ring may hold more.
                    let from = clips.ring.back().map_or(0, |p| p.time) - i64::from(seconds) * SECOND;
                    let skip = clips.ring.iter().rposition(|p| p.key && p.time <= from).unwrap_or(0);
                    let clip: Vec<Packet> = clips.ring.iter().skip(skip).cloned().collect();
                    let now = config::current();
                    let sound: Vec<save::Sound> = heard
                        .iter()
                        .filter_map(|(source, ring)| {
                            let volume = if *source == Source::Mic { now.mic_volume } else { 100 };
                            let on = if *source == Source::Mic { now.mic } else { now.audio };
                            let chunks: Vec<audio::Chunk> = ring.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().collect();
                            // Discord is a source only when something of it was heard.
                            (on && (*source != Source::Voice || !chunks.is_empty())).then_some(save::Sound { name: name_of(*source), chunks, volume })
                        })
                        .collect();
                    let end = time + SECOND / i64::from(clips.fps);
                    std::thread::spawn(move || {
                        let format = format;
                        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                        crate::saved(save::write(&path, &format.0, &clip, end, &sound).map(|()| path));
                    });
                }
                Ok(Command::Record(path)) if recording.is_none() => {
                    let now = config::current();
                    let heard = heard
                        .iter()
                        .filter(|(source, _)| match source {
                            Source::Pc => now.audio,
                            Source::Voice => now.audio && now.tracks && audio::discord().is_some(),
                            Source::Mic => now.mic,
                        })
                        .map(|(source, ring)| (*source, ring.clone()))
                        .collect();
                    let wanted = now.recording();
                    if !settings.records_like(&wanted) {
                        match Line::new(&adapter, other.as_ref(), &device, &context, &composed, (width, height), &wanted, 2 * SECOND) {
                            Ok(line) => own = Some(line),
                            Err(e) => {
                                crate::recorded(Err(e));
                                continue;
                            }
                        }
                    }
                    let line = own.as_mut().unwrap_or(&mut clips);
                    (line.force_key, line.dirty) = (true, true);
                    let asked = line.ring.back().map_or(0, |p| p.time);
                    recording = Some(Recording { path, heard, writer: None, start: 0, pending: None, sound_to: 0, asked, paused: false, cut: None, failed: None });
                }
                Ok(Command::Pause(hold)) => {
                    if let Some(one) = &mut recording {
                        let line = own.as_mut().unwrap_or(&mut clips);
                        let done = match (hold, one.paused) {
                            (true, false) => one.pause(SECOND / i64::from(line.fps)),
                            (false, true) => {
                                (line.force_key, line.dirty) = (true, true);
                                one.resume(time)
                            }
                            _ => Ok(()),
                        };
                        if let Err(e) = done {
                            one.failed = Some(e);
                            (recording, own) = (None, None);
                        }
                    }
                }
                // The file is closed before its encoder goes.
                Ok(Command::Stop) => {
                    recording = None;
                    own = None;
                }
                _ => {}
            }
        }
    }
}

/// Stores what the encoder finished and counts the frames it asks for, without waiting.
unsafe fn take_events(events: &IMFMediaEventGenerator, encoder: &IMFTransform, ring: &mut VecDeque<Packet>, wanted: &mut u32, span: i64) -> Result<()> {
    unsafe {
        loop {
            let event = match events.GetEvent(MF_EVENT_FLAG_NO_WAIT) {
                Ok(event) => event,
                Err(e) if e.code() == MF_E_NO_EVENTS_AVAILABLE => return Ok(()),
                Err(e) => return Err(e),
            };
            let kind = event.GetType()? as i32;
            if kind == METransformNeedInput.0 {
                *wanted += 1;
            } else if kind == METransformHaveOutput.0 {
                if let Some(packet) = output_packet(encoder)? {
                    ring.push_back(packet);
                    trim(ring, span);
                }
            }
        }
    }
}

/// The frame the encoder finished, if it was one and not a change of format.
unsafe fn output_packet(encoder: &IMFTransform) -> Result<Option<Packet>> {
    unsafe {
        let mut out = [MFT_OUTPUT_DATA_BUFFER::default()];
        let mut status = 0;
        let result = encoder.ProcessOutput(0, &mut out, &mut status);
        let sample = ManuallyDrop::take(&mut out[0].pSample);
        drop(ManuallyDrop::take(&mut out[0].pEvents));
        match result {
            Ok(()) => {
                let sample = sample.ok_or(E_FAIL)?;
                let buffer = sample.ConvertToContiguousBuffer()?;
                let (mut data, mut len) = (std::ptr::null_mut(), 0);
                buffer.Lock(&mut data, None, Some(&mut len))?;
                let bytes: Arc<[u8]> = std::slice::from_raw_parts(data, len as usize).into();
                buffer.Unlock()?;
                Ok(Some(Packet {
                    data: bytes,
                    time: sample.GetSampleTime()?,
                    key: sample.GetUINT32(&MFSampleExtension_CleanPoint).unwrap_or(0) != 0,
                }))
            }
            Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                encoder.SetOutputType(0, &encoder.GetOutputAvailableType(0, 0)?, 0)?;
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }
}

/// Records for as long as the program runs, starting over when a session ends.
pub fn run(requests: Receiver<Command>) {
    unsafe {
        if let Err(e) = CoInitializeEx(None, COINIT_MULTITHREADED).ok().and_then(|()| MFStartup(MF_VERSION, MFSTARTUP_FULL)) {
            log::note("ERROR", &format!("Media Foundation did not start: {:#010x}", e.code().0));
            return;
        }
        let heard = [Source::Pc, Source::Voice, Source::Mic].map(|source| (source, Heard::default()));
        for (source, ring) in &heard {
            let (source, ring) = (*source, ring.clone());
            std::thread::spawn(move || audio::listen(ring, source));
        }
        let mut last = 0;
        loop {
            if let Err(e) = session(&requests, &heard) {
                // While locked it fails every second: log each reason once.
                if e.code().0 != last {
                    last = e.code().0;
                    log::note("WARN", &format!("recording stopped: {last:#010x}"));
                }
                // Nothing is being recorded: a request now has nothing to save.
                match requests.try_recv() {
                    Ok(Command::Save(..)) => crate::saved(Err(e)),
                    Ok(Command::Record(_)) => crate::recorded(Err(e)),
                    _ => {}
                }
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trim_keeps_at_least_the_wanted_span_from_a_keyframe() {
        let mut ring: VecDeque<Packet> = (0..100).map(|i| Packet { data: Vec::new().into(), time: i, key: i % 10 == 0 }).collect();
        trim(&mut ring, 30);
        assert!(ring[0].key);
        assert_eq!(ring[0].time, 60);
    }
}
