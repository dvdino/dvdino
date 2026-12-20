//! Реалізація для Windows: COM-обʼєкти IMAPI2 / IMAPI2FS.

use super::{BurnCallback, BurnOptions, BurnProgress, BurnStage, Drive, Media};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use windows::core::{implement, Interface, Ref, BSTR, GUID, HRESULT, PCWSTR};
use windows::Win32::Foundation::{E_NOTIMPL, VARIANT_BOOL, VARIANT_FALSE, VARIANT_TRUE};
use windows::Win32::Storage::Imapi::*;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, IConnectionPointContainer, IDispatch,
    IDispatch_Impl, ITypeInfo, CLSCTX_ALL, COINIT_MULTITHREADED, DISPATCH_FLAGS, DISPPARAMS,
    EXCEPINFO, SAFEARRAY,
};
use windows::Win32::System::Ole::{
    SafeArrayAccessData, SafeArrayDestroy, SafeArrayGetLBound, SafeArrayGetUBound,
    SafeArrayUnaccessData,
};
use windows::Win32::System::Variant::VARIANT;

/// Ініціалізує COM у поточному потоці й прибирає за собою.
struct Com(bool);
impl Com {
    fn init() -> Self {
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        // RPC_E_CHANGED_MODE: потік уже має інший режим — працюємо в ньому, але не закриваємо.
        Com(hr.is_ok())
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

fn create<T: Interface>(clsid: &GUID) -> windows::core::Result<T> {
    unsafe { CoCreateInstance(clsid, None, CLSCTX_ALL) }
}

fn vb(b: bool) -> VARIANT_BOOL {
    if b {
        VARIANT_TRUE
    } else {
        VARIANT_FALSE
    }
}

/// Відомі коди помилок IMAPI2 — зрозумілою мовою.
fn explain(e: &windows::core::Error) -> String {
    let code = e.code().0 as u32;
    let text = match code {
        0xC0AA0202 => "no disc, or the drive can't read it",
        0xC0AA0203 => "the drive doesn't support this kind of disc",
        0xC0AA0205 => "there is no disc in the drive",
        0xC0AA0206 => "another program is using the drive",
        0xC0AA0208 => "the disc is write-protected",
        0xC0AA0209 => "the disc isn't blank — use a blank disc",
        0xC0AA020A => "the disc is closed for writing",
        0xC0AA0302 => "burning cancelled",
        0xC0AA0407 | 0xC0AAB120 | 0xC0AA0408 => "not enough space on the disc",
        0xC0AA020F => "write error — try another disc or a lower speed",
        0xC0AA0300 => "the drive doesn't respond",
        _ => "",
    };
    if text.is_empty() {
        format!("{} (0x{code:08X})", e.message().trim())
    } else {
        format!("{text} (0x{code:08X})")
    }
}

fn err(what: &str) -> impl Fn(windows::core::Error) -> String + '_ {
    move |e| format!("{what}: {}", explain(&e))
}

/// Створює образ файлової системи DVD-Video з папки `src`.
fn build_image(
    src: &Path,
    volume: &str,
    defaults: impl FnOnce(&IFileSystemImage) -> windows::core::Result<()>,
) -> Result<IFileSystemImage, String> {
    let fsi: IFileSystemImage = create(&MsftFileSystemImage).map_err(err("IMAPI2FS is unavailable"))?;
    unsafe {
        defaults(&fsi).map_err(err("Couldn't set up the image"))?;
        // DVD-Video: UDF 1.02 + ISO 9660 (міст), без Joliet.
        fsi.SetFileSystemsToCreate(FsiFileSystems(FsiFileSystemISO9660.0 | FsiFileSystemUDF.0))
            .map_err(err("Image file system"))?;
        fsi.SetUDFRevision(0x102).map_err(err("UDF 1.02"))?;
        fsi.SetVolumeName(&BSTR::from(volume)).map_err(err("Disc name"))?;
        let root = fsi.Root().map_err(err("Image root"))?;
        let dir = src.to_string_lossy().to_string();
        root.AddTree(&BSTR::from(dir.as_str()), VARIANT_FALSE)
            .map_err(err("Couldn't add the disc files"))?;
    }
    Ok(fsi)
}

pub fn make_iso(
    src: &Path,
    out: &Path,
    volume: &str,
    dual_layer: bool,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<(), String> {
    let _com = Com::init();
    let media = if dual_layer { IMAPI_MEDIA_TYPE_DVDPLUSR_DUALLAYER } else { IMAPI_MEDIA_TYPE_DVDPLUSR };
    let fsi = build_image(src, volume, |f| unsafe { f.ChooseImageDefaultsForMediaType(media) })?;
    let result = unsafe { fsi.CreateResultImage() }.map_err(err("Couldn't build the image (maybe it doesn't fit on the disc)"))?;
    let (stream, total) = unsafe {
        let blocks = result.TotalBlocks().map_err(err("Image size"))? as u64;
        let bs = result.BlockSize().map_err(err("Block size"))? as u64;
        (result.ImageStream().map_err(err("Image stream"))?, blocks * bs)
    };

    let mut write = || -> Result<(), String> {
        let f = File::create(out).map_err(|e| format!("Couldn't create {}: {e}", out.display()))?;
        let mut w = BufWriter::with_capacity(4 << 20, f);
        let mut buf = vec![0u8; 4 << 20];
        let mut done = 0u64;
        on_progress(0, total);
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err("Cancelled".into());
            }
            let mut read = 0u32;
            let hr: HRESULT = unsafe { stream.Read(buf.as_mut_ptr().cast(), buf.len() as u32, Some(&mut read)) };
            hr.ok().map_err(err("Reading the image"))?;
            if read == 0 {
                break;
            }
            w.write_all(&buf[..read as usize]).map_err(|e| format!("Writing the ISO: {e}"))?;
            done += read as u64;
            on_progress(done, total);
        }
        w.flush().map_err(|e| format!("Writing the ISO: {e}"))?;
        Ok(())
    };
    let r = write();
    if r.is_err() {
        let _ = std::fs::remove_file(out);
    }
    r
}

fn bstr(r: windows::core::Result<BSTR>) -> String {
    r.map(|b| b.to_string().trim().to_string()).unwrap_or_default()
}

/// Перший шлях із SAFEARRAY рядків (VolumePathNames), наприклад `E:\`.
unsafe fn first_string(psa: *mut SAFEARRAY) -> Option<String> {
    if psa.is_null() {
        return None;
    }
    let out = (|| {
        let lb = SafeArrayGetLBound(psa, 1).ok()?;
        let ub = SafeArrayGetUBound(psa, 1).ok()?;
        if ub < lb {
            return None;
        }
        let mut data = std::ptr::null_mut();
        SafeArrayAccessData(psa, &mut data).ok()?;
        let vars = std::slice::from_raw_parts(data as *const VARIANT, (ub - lb + 1) as usize);
        let s = vars.first().and_then(|v| BSTR::try_from(v).ok()).map(|b| b.to_string());
        let _ = SafeArrayUnaccessData(psa);
        s
    })();
    let _ = SafeArrayDestroy(psa);
    out
}

fn media_name(t: IMAPI_MEDIA_PHYSICAL_TYPE) -> &'static str {
    match t {
        IMAPI_MEDIA_TYPE_CDROM => "CD-ROM",
        IMAPI_MEDIA_TYPE_CDR => "CD-R",
        IMAPI_MEDIA_TYPE_CDRW => "CD-RW",
        IMAPI_MEDIA_TYPE_DVDROM => "DVD-ROM",
        IMAPI_MEDIA_TYPE_DVDRAM => "DVD-RAM",
        IMAPI_MEDIA_TYPE_DVDPLUSR => "DVD+R",
        IMAPI_MEDIA_TYPE_DVDPLUSRW => "DVD+RW",
        IMAPI_MEDIA_TYPE_DVDPLUSR_DUALLAYER => "DVD+R DL",
        IMAPI_MEDIA_TYPE_DVDDASHR => "DVD-R",
        IMAPI_MEDIA_TYPE_DVDDASHRW => "DVD-RW",
        IMAPI_MEDIA_TYPE_DVDDASHR_DUALLAYER => "DVD-R DL",
        IMAPI_MEDIA_TYPE_DVDPLUSRW_DUALLAYER => "DVD+RW DL",
        IMAPI_MEDIA_TYPE_BDROM | IMAPI_MEDIA_TYPE_BDR | IMAPI_MEDIA_TYPE_BDRE => "Blu-ray",
        _ => "unknown disc",
    }
}

fn detect_media(recorder: &IDiscRecorder2) -> Media {
    let Ok(format) = create::<IDiscFormat2Data>(&MsftDiscFormat2Data) else {
        return Media::None;
    };
    unsafe {
        if format.SetRecorder(recorder).is_err() {
            return Media::None;
        }
        let Ok(t) = format.CurrentPhysicalMediaType() else {
            return Media::None;
        };
        if t == IMAPI_MEDIA_TYPE_UNKNOWN {
            return Media::None;
        }
        let dvd = matches!(
            t,
            IMAPI_MEDIA_TYPE_DVDRAM
                | IMAPI_MEDIA_TYPE_DVDPLUSR
                | IMAPI_MEDIA_TYPE_DVDPLUSRW
                | IMAPI_MEDIA_TYPE_DVDPLUSR_DUALLAYER
                | IMAPI_MEDIA_TYPE_DVDDASHR
                | IMAPI_MEDIA_TYPE_DVDDASHRW
                | IMAPI_MEDIA_TYPE_DVDDASHR_DUALLAYER
                | IMAPI_MEDIA_TYPE_DVDPLUSRW_DUALLAYER
        );
        let supported = format.IsCurrentMediaSupported(recorder).map(|v| v.as_bool()).unwrap_or(false);
        if !dvd || !supported {
            return Media::Unsupported { kind: media_name(t).to_string() };
        }
        let blank = format.MediaHeuristicallyBlank().map(|v| v.as_bool()).unwrap_or(false);
        let free = format.FreeSectorsOnMedia().unwrap_or(0).max(0) as u64 * 2048;
        Media::Dvd {
            kind: media_name(t).to_string(),
            dual_layer: matches!(
                t,
                IMAPI_MEDIA_TYPE_DVDPLUSR_DUALLAYER | IMAPI_MEDIA_TYPE_DVDDASHR_DUALLAYER | IMAPI_MEDIA_TYPE_DVDPLUSRW_DUALLAYER
            ),
            rewritable: matches!(
                t,
                IMAPI_MEDIA_TYPE_DVDRAM | IMAPI_MEDIA_TYPE_DVDPLUSRW | IMAPI_MEDIA_TYPE_DVDDASHRW | IMAPI_MEDIA_TYPE_DVDPLUSRW_DUALLAYER
            ),
            blank,
            free_bytes: free,
        }
    }
}

fn open_recorder(id: &str) -> Result<IDiscRecorder2, String> {
    let rec: IDiscRecorder2 = create(&MsftDiscRecorder2).map_err(err("IMAPI2 is unavailable"))?;
    unsafe { rec.InitializeDiscRecorder(&BSTR::from(id)) }.map_err(err("The drive is unavailable"))?;
    Ok(rec)
}

pub fn free_space(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let w: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut free = 0u64;
    unsafe { GetDiskFreeSpaceExW(PCWSTR(w.as_ptr()), Some(&mut free), None, None) }.ok()?;
    Some(free)
}

pub fn list_drives() -> Result<Vec<Drive>, String> {
    let _com = Com::init();
    let master: IDiscMaster2 = create(&MsftDiscMaster2).map_err(err("The Windows disc burning service is unavailable"))?;
    let mut out = Vec::new();
    unsafe {
        if !master.IsSupportedEnvironment().map(|v| v.as_bool()).unwrap_or(false) {
            return Ok(out);
        }
        let n = master.Count().unwrap_or(0);
        for i in 0..n {
            let Ok(id) = master.get_Item(i) else { continue };
            let id = id.to_string();
            let Ok(rec) = open_recorder(&id) else { continue };
            // Пропускаємо приводи, які взагалі не записують дані.
            if let Ok(f) = create::<IDiscFormat2Data>(&MsftDiscFormat2Data) {
                if !f.IsRecorderSupported(&rec).map(|v| v.as_bool()).unwrap_or(false) {
                    continue;
                }
            }
            let letter = rec
                .VolumePathNames()
                .ok()
                .and_then(|p| first_string(p))
                .map(|s| s.trim_end_matches('\\').to_string())
                .unwrap_or_default();
            let name = format!("{} {}", bstr(rec.VendorId()), bstr(rec.ProductId())).trim().to_string();
            out.push(Drive { media: detect_media(&rec), id, letter, name });
        }
    }
    Ok(out)
}

/// Отримує події запису від IMAPI2 і передає прогрес у DVDino.
#[implement(DDiscFormat2DataEvents)]
struct Sink {
    cb: BurnCallback,
    cancel: Arc<AtomicBool>,
}

impl Sink_Impl {
    fn handle(&self, object: Option<&IDispatch>, progress: Option<&IDispatch>) {
        if self.cancel.load(Ordering::Relaxed) {
            if let Some(f) = object.and_then(|o| o.cast::<IDiscFormat2Data>().ok()) {
                let _ = unsafe { f.CancelWrite() };
            }
        }
        let Some(args) = progress.and_then(|p| p.cast::<IDiscFormat2DataEventArgs>().ok()) else {
            return;
        };
        unsafe {
            let action = args.CurrentAction().unwrap_or(IMAPI_FORMAT2_DATA_WRITE_ACTION_VALIDATING_MEDIA);
            let start = args.StartLba().unwrap_or(0) as i64;
            let count = args.SectorCount().unwrap_or(0).max(0) as u64;
            let last = args.LastWrittenLba().unwrap_or(0) as i64;
            let written = (last - start).clamp(0, count as i64) as u64;
            let p = match action {
                IMAPI_FORMAT2_DATA_WRITE_ACTION_WRITING_DATA => {
                    BurnProgress { stage: BurnStage::Writing, done: written, total: count }
                }
                IMAPI_FORMAT2_DATA_WRITE_ACTION_FINALIZATION => {
                    BurnProgress { stage: BurnStage::Finishing, done: count, total: count }
                }
                IMAPI_FORMAT2_DATA_WRITE_ACTION_VERIFYING => {
                    BurnProgress { stage: BurnStage::Verifying, done: 0, total: count }
                }
                IMAPI_FORMAT2_DATA_WRITE_ACTION_COMPLETED => {
                    BurnProgress { stage: BurnStage::Finishing, done: count, total: count }
                }
                _ => BurnProgress { stage: BurnStage::Preparing, done: 0, total: count },
            };
            (self.cb)(p);
        }
    }
}

impl DDiscFormat2DataEvents_Impl for Sink_Impl {
    fn Update(&self, object: Ref<IDispatch>, progress: Ref<IDispatch>) -> windows::core::Result<()> {
        self.handle(object.ok().ok(), progress.ok().ok());
        Ok(())
    }
}

impl IDispatch_Impl for Sink_Impl {
    fn GetTypeInfoCount(&self) -> windows::core::Result<u32> {
        Ok(0)
    }
    fn GetTypeInfo(&self, _itinfo: u32, _lcid: u32) -> windows::core::Result<ITypeInfo> {
        Err(E_NOTIMPL.into())
    }
    fn GetIDsOfNames(
        &self,
        _riid: *const GUID,
        _names: *const PCWSTR,
        _count: u32,
        _lcid: u32,
        _ids: *mut i32,
    ) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn Invoke(
        &self,
        dispid: i32,
        _riid: *const GUID,
        _lcid: u32,
        _flags: DISPATCH_FLAGS,
        params: *const DISPPARAMS,
        _result: *mut VARIANT,
        _excep: *mut EXCEPINFO,
        _argerr: *mut u32,
    ) -> windows::core::Result<()> {
        // Подія Update(object, progress) — аргументи в DISPPARAMS ідуть у зворотному порядку.
        if dispid == DISPID_DDISCFORMAT2DATAEVENTS_UPDATE as i32 && !params.is_null() {
            let p = unsafe { &*params };
            if p.cArgs >= 2 && !p.rgvarg.is_null() {
                let args = unsafe { std::slice::from_raw_parts(p.rgvarg, p.cArgs as usize) };
                let progress = IDispatch::try_from(&args[0]).ok();
                let object = IDispatch::try_from(&args[1]).ok();
                self.handle(object.as_ref(), progress.as_ref());
            }
        }
        Ok(())
    }
}

pub fn burn(
    src: &Path,
    drive_id: &str,
    opts: &BurnOptions,
    cancel: Arc<AtomicBool>,
    on_progress: BurnCallback,
) -> Result<(), String> {
    let _com = Com::init();
    let rec = open_recorder(drive_id)?;
    let format: IDiscFormat2Data = create(&MsftDiscFormat2Data).map_err(err("IMAPI2 is unavailable"))?;
    on_progress(BurnProgress { stage: BurnStage::Preparing, done: 0, total: 0 });
    unsafe {
        format.SetRecorder(&rec).map_err(err("Drive"))?;
        if !format.IsCurrentMediaSupported(&rec).map(|v| v.as_bool()).unwrap_or(false) {
            return Err("There is no blank DVD in the drive, or the drive can't write to it".into());
        }
        if !format.MediaHeuristicallyBlank().map(|v| v.as_bool()).unwrap_or(false) {
            return Err("The disc isn't blank. Insert a blank disc (erase a DVD±RW first)".into());
        }
        format.SetClientName(&BSTR::from("DVDino")).map_err(err("Drive"))?;
        // Закрити диск після запису — інакше побутові плеєри його не прочитають.
        format.SetForceMediaToBeClosed(vb(true)).map_err(err("Drive"))?;
        if let Ok(v) = format.cast::<IBurnVerification>() {
            let level = if opts.verify { IMAPI_BURN_VERIFICATION_QUICK } else { IMAPI_BURN_VERIFICATION_NONE };
            let _ = v.SetBurnVerificationLevel(level);
        }
    }

    let fsi = build_image(src, &opts.volume, |f| unsafe { f.ChooseImageDefaults(&rec) })?;
    unsafe {
        let used = fsi.UsedBlocks().unwrap_or(0) as i64;
        let free = format.FreeSectorsOnMedia().unwrap_or(i32::MAX) as i64;
        if used > free {
            return Err(format!(
                "Doesn't fit on the disc: needs {:.2} GB, free {:.2} GB",
                used as f64 * 2048.0 / 1e9,
                free as f64 * 2048.0 / 1e9
            ));
        }
    }
    let result = unsafe { fsi.CreateResultImage() }.map_err(err("Couldn't build the disc image"))?;
    let stream = unsafe { result.ImageStream() }.map_err(err("Image stream"))?;

    let sink: DDiscFormat2DataEvents = Sink { cb: on_progress.clone(), cancel: cancel.clone() }.into();
    let cp = unsafe {
        format
            .cast::<IConnectionPointContainer>()
            .and_then(|c| c.FindConnectionPoint(&DDiscFormat2DataEvents::IID))
    }
    .ok();
    let cookie = cp.as_ref().and_then(|cp| unsafe { cp.Advise(&sink) }.ok());

    let r = unsafe { format.Write(&stream) };

    if let (Some(cp), Some(c)) = (cp.as_ref(), cookie) {
        let _ = unsafe { cp.Unadvise(c) };
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("Burning cancelled".into());
    }
    r.map_err(err("Burning the disc failed"))?;
    on_progress(BurnProgress { stage: BurnStage::Finishing, done: 1, total: 1 });
    if opts.eject {
        let _ = unsafe { rec.EjectMedia() };
    }
    Ok(())
}
