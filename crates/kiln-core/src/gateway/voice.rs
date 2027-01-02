use anyhow::{Result, ensure};
use libloading::Library;
use serde::{Deserialize, Serialize};
use std::{
    ffi::{CString, c_char, c_void},
    mem::offset_of,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    ptr::null,
};

const PARTS: [&str; 7] = [
    "duration_predictor.int8.onnx",
    "text_encoder.int8.onnx",
    "vector_estimator.int8.onnx",
    "vocoder.int8.onnx",
    "tts.json",
    "unicode_indexer.bin",
    "voice.bin",
];

#[derive(Deserialize, Serialize)]
pub(super) struct Line {
    pub(super) folder: PathBuf,
    pub(super) wav: PathBuf,
    pub(super) text: String,
    pub(super) language: String,
    pub(super) sid: i32,
    pub(super) speed: f32,
    pub(super) threads: i32,
}

// Layout of SherpaOnnxOfflineTtsConfig in the c-api.h of the release pinned in abilities.json.
#[repr(C)]
struct Model {
    vits: [usize; 7],
    threads: i32,
    debug: i32,
    provider: *const c_char,
    unused: [usize; 37],
    supertonic: [*const c_char; 7],
    rules: *const c_char,
    sentences: i32,
    archives: *const c_char,
    silence: f32,
}

// Layout of SherpaOnnxGenerationConfig.
#[repr(C)]
struct Delivery {
    silence: f32,
    speed: f32,
    sid: i32,
    reference: *const f32,
    length: i32,
    rate: i32,
    transcript: *const c_char,
    steps: i32,
    extra: *const c_char,
    unused: [usize; 6],
}

// Layout of SherpaOnnxGeneratedAudio.
#[repr(C)]
struct Audio {
    samples: *const f32,
    count: i32,
    rate: i32,
}

const _: () = {
    assert!(offset_of!(Model, provider) == 64 && offset_of!(Model, supertonic) == 368);
    assert!(offset_of!(Model, silence) == 448 && size_of::<Model>() == 456);
    assert!(offset_of!(Delivery, steps) == 40 && offset_of!(Delivery, extra) == 48);
    assert!(size_of::<Delivery>() == 104 && size_of::<Audio>() == 16);
};

type Create = unsafe extern "C" fn(*const Model) -> *const c_void;
type Generate = unsafe extern "C" fn(
    *const c_void,
    *const c_char,
    *const Delivery,
    *const c_void,
    *const c_void,
) -> *const Audio;
type Write = unsafe extern "C" fn(*const f32, i32, i32, *const c_char) -> i32;

fn path(file: &Path) -> Result<CString> {
    Ok(CString::new(file.as_os_str().as_bytes())?)
}

pub(super) fn say(line: &Line) -> Result<()> {
    let voice = line.folder.join("voice");
    let files: Vec<_> = PARTS
        .iter()
        .map(|name| path(&voice.join(name)))
        .collect::<Result<_>>()?;
    let text = CString::new(line.text.as_str())?;
    let wav = path(&line.wav)?;
    let extra = CString::new(serde_json::json!({"lang":line.language}).to_string())?;
    let model = Model {
        vits: [0; 7],
        threads: line.threads,
        debug: 0,
        provider: c"cpu".as_ptr(),
        unused: [0; 37],
        supertonic: std::array::from_fn(|n| files[n].as_ptr()),
        rules: null(),
        sentences: 1,
        archives: null(),
        silence: 0.2,
    };
    let delivery = Delivery {
        silence: 0.2,
        speed: line.speed,
        sid: line.sid,
        reference: null(),
        length: 0,
        rate: 0,
        transcript: null(),
        steps: 8,
        extra: extra.as_ptr(),
        unused: [0; 6],
    };
    // SAFETY: the library comes from a release checked by digest whose header these types follow.
    // Every pointer stays valid until the process ends the call, and the library stays loaded.
    unsafe {
        let library = Box::leak(Box::new(Library::new(
            line.folder.join("bin/lib/libsherpa-onnx-c-api.so"),
        )?));
        let create = library.get::<Create>(b"SherpaOnnxCreateOfflineTts")?;
        let generate = library.get::<Generate>(b"SherpaOnnxOfflineTtsGenerateWithConfig")?;
        let write = library.get::<Write>(b"SherpaOnnxWriteWave")?;
        let speaker = create(&model);
        ensure!(!speaker.is_null(), "The voice did not load");
        let audio = generate(speaker, text.as_ptr(), &delivery, null(), null()).as_ref();
        let Some(audio) = audio.filter(|audio| audio.count > 0) else {
            anyhow::bail!("No speech was made");
        };
        ensure!(
            write(audio.samples, audio.count, audio.rate, wav.as_ptr()) == 1,
            "Could not save the speech"
        );
    }
    Ok(())
}
