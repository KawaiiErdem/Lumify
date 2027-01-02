//! Android JNI bridge & platform hooks for `com.lumistudio.lumify.LumifyActivity`.
//!
//! Provides:
//! - Incoming `lumify://jam/...`, `lumify://blend/...`, and `lumify://auth/callback?...` deep links
//! - Dynamic orientation locking (Portrait on phones, Sensor/Landscape ONLY in Fullscreen Lyrics, Free on tablets)
//! - Native browser launch (`Intent.ACTION_VIEW`) for Google/Discord OAuth PKCE
//! - Native Android `MediaSession` lock-screen/Bluetooth play/pause/next/prev controls
//! - App sandbox storage path (`Context.getFilesDir()`)

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

static DEEPLINK_QUEUE: OnceLock<Mutex<Vec<String>>> = OnceLock::new();
static MEDIA_CMD_QUEUE: OnceLock<Mutex<Vec<MediaCommand>>> = OnceLock::new();
static ANDROID_DATA_DIR: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();

#[cfg(target_os = "android")]
static ANDROID_JNI_REFS: OnceLock<Mutex<Option<(usize, usize)>>> = OnceLock::new();

/// Registers the latest live `JavaVM` and `LumifyActivity` global reference from `android_main(app)`.
/// CRITICAL: `ndk_context::android_context().context()` holds `android.app.Application` in
/// `android-activity 0.6`, NOT `LumifyActivity`! Using a Mutex allows updating cleanly if Android
/// recreates the Activity inside the same process.
#[cfg(target_os = "android")]
pub fn set_android_activity(vm_ptr: *mut std::ffi::c_void, activity_ptr: *mut std::ffi::c_void) {
    if !vm_ptr.is_null() && !activity_ptr.is_null() {
        let cell = ANDROID_JNI_REFS.get_or_init(|| Mutex::new(None));
        if let Ok(mut guard) = cell.lock() {
            *guard = Some((vm_ptr as usize, activity_ptr as usize));
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaCommand {
    Play,
    Pause,
    Toggle,
    Next,
    Prev,
}

pub fn push_deeplink(url: String) {
    let q = DEEPLINK_QUEUE.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut guard) = q.lock() {
        guard.push(url);
    }
}

pub fn drain_deeplinks() -> Vec<String> {
    let q = DEEPLINK_QUEUE.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut guard) = q.lock() {
        std::mem::take(&mut *guard)
    } else {
        Vec::new()
    }
}

pub fn push_media_command(cmd: MediaCommand) {
    let q = MEDIA_CMD_QUEUE.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut guard) = q.lock() {
        guard.push(cmd);
    }
}

pub fn drain_media_commands() -> Vec<MediaCommand> {
    let q = MEDIA_CMD_QUEUE.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut guard) = q.lock() {
        std::mem::take(&mut *guard)
    } else {
        Vec::new()
    }
}

pub fn set_android_data_dir(dir: PathBuf) {
    let cell = ANDROID_DATA_DIR.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = cell.lock() {
        *guard = Some(dir);
    }
}

pub fn app_data_dir() -> PathBuf {
    if let Some(cell) = ANDROID_DATA_DIR.get()
        && let Ok(guard) = cell.lock()
        && let Some(dir) = guard.as_ref()
    {
        return dir.clone();
    }
    lumify_core::LumifyStore::default_data_dir()
}

/// Computes whether the screen should lock to portrait vs allow sensor rotation:
/// - Tablets (`is_tablet == true`): ALWAYS allow free portrait & landscape rotation.
/// - Phones (`is_tablet == false`): LOCKED to portrait EXCEPT when `fullscreen_lyrics == true`!
pub fn should_allow_landscape_rotation(is_tablet: bool, fullscreen_lyrics: bool) -> bool {
    is_tablet || fullscreen_lyrics
}

#[cfg(target_os = "android")]
mod android_jni {
    use super::*;
    use jni::JNIEnv;
    use jni::objects::{JClass, JObject, JString, JValue};
    use jni::sys::jint;

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_lumistudio_lumify_LumifyActivity_nativeOnDeepLink(
        mut env: JNIEnv,
        _class: JClass,
        url: JString,
    ) {
        if let Ok(s) = env.get_string(&url) {
            let txt: String = s.into();
            if !txt.trim().is_empty() {
                push_deeplink(txt);
            }
        }
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_lumistudio_lumify_LumifyActivity_nativeOnMediaCommand(
        _env: JNIEnv,
        _class: JClass,
        code: jint,
    ) {
        let cmd = match code {
            1 => MediaCommand::Play,
            2 => MediaCommand::Pause,
            3 => MediaCommand::Toggle,
            4 => MediaCommand::Next,
            5 => MediaCommand::Prev,
            _ => return,
        };
        push_media_command(cmd);
    }

    fn with_activity<F>(f: F) -> bool
    where
        F: FnOnce(&mut JNIEnv<'_>, &JObject<'_>) -> bool,
    {
        let (vm_ptr, act_ptr) = ANDROID_JNI_REFS
            .get()
            .and_then(|m| m.lock().ok().and_then(|g| *g))
            .map(|(vm, act)| (vm as *mut std::ffi::c_void, act as *mut std::ffi::c_void))
            .unwrap_or_else(|| {
                let ctx = ndk_context::android_context();
                (ctx.vm(), ctx.context())
            });
        if vm_ptr.is_null() || act_ptr.is_null() {
            log::error!("Lumify JNI: vm_ptr or activity_ptr is null");
            return false;
        }
        let Ok(vm) = (unsafe { jni::JavaVM::from_raw(vm_ptr.cast()) }) else {
            log::error!("Lumify JNI: JavaVM::from_raw failed");
            return false;
        };
        let Ok(mut env) = vm.attach_current_thread() else {
            log::error!("Lumify JNI: attach_current_thread failed");
            return false;
        };
        let activity = unsafe { JObject::from_raw(act_ptr.cast()) };
        let ok = f(&mut env, &activity);
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_describe();
            let _ = env.exception_clear();
        }
        std::mem::forget(activity);
        ok
    }

    pub fn open_browser(url: &str) -> bool {
        with_activity(|env, act| {
            let Ok(jurl) = env.new_string(url) else {
                return false;
            };
            match env.call_method(
                act,
                "openUrlInBrowser",
                "(Ljava/lang/String;)V",
                &[JValue::Object(&JObject::from(jurl))],
            ) {
                Ok(_) => true,
                Err(e) => {
                    log::error!("Lumify JNI openUrlInBrowser failed: {e}");
                    false
                }
            }
        })
    }

    pub fn set_orientation(allow_landscape: bool) {
        let _ = with_activity(|env, act| {
            env.call_method(
                act,
                "setAllowLandscape",
                "(Z)V",
                &[JValue::Bool(u8::from(allow_landscape))],
            )
            .is_ok()
        });
    }

    pub fn sync_media_session(title: &str, artist: &str, is_playing: bool) {
        let _ = with_activity(|env, act| {
            let Ok(jt) = env.new_string(title) else {
                return false;
            };
            let Ok(ja) = env.new_string(artist) else {
                return false;
            };
            env.call_method(
                act,
                "updateMediaSession",
                "(Ljava/lang/String;Ljava/lang/String;Z)V",
                &[
                    JValue::Object(&JObject::from(jt)),
                    JValue::Object(&JObject::from(ja)),
                    JValue::Bool(u8::from(is_playing)),
                ],
            )
            .is_ok()
        });
    }
}

pub fn init_platform_hooks() {
    #[cfg(target_os = "android")]
    {
        lumify_providers::register_android_browser_opener(android_jni::open_browser);
    }
}

pub fn open_external_url(url: &str) -> bool {
    #[cfg(target_os = "android")]
    {
        android_jni::open_browser(url)
    }
    #[cfg(not(target_os = "android"))]
    {
        lumify_providers::open_url_in_browser(url).is_ok()
    }
}

pub fn apply_orientation_lock(is_tablet: bool, fullscreen_lyrics: bool) {
    let allow = should_allow_landscape_rotation(is_tablet, fullscreen_lyrics);
    #[cfg(target_os = "android")]
    {
        android_jni::set_orientation(allow);
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = allow;
    }
}

pub fn update_native_media_session(title: &str, artist: &str, is_playing: bool) {
    #[cfg(target_os = "android")]
    {
        android_jni::sync_media_session(title, artist, is_playing);
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (title, artist, is_playing);
    }
}
