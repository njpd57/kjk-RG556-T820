//! What the game needs from Android (docs/ANDROID.md): its start from the
//! activity, and the things only Java can do for it. Those are starting the
//! app again, choosing a game's folder and opening a web page.
//!
//! The activity is `com.kjk.android.MainActivity` (`android/`). The methods
//! this module calls on it must keep these names and signatures.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use bevy::prelude::*;
use jni::objects::{JObject, JString, JValue};
use jni::{Env, JavaVM, jni_sig, jni_str};

use crate::runtime::{RunOptions, Scene};

/// The copy of a game's folder into the app's storage, as the activity
/// reports it.
#[derive(Debug, Clone)]
pub enum Copying {
    Running {
        done: u64,
        total: u64,
        file: String,
    },
    /// The folder it was copied to, or why it was not.
    Done(Result<PathBuf, String>),
}

/// The game being copied (its `vfs::Game::key`) and how far along it is.
static COPY: Mutex<Option<(String, Copying)>> = Mutex::new(None);

fn copy_slot() -> std::sync::MutexGuard<'static, Option<(String, Copying)>> {
    COPY.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Called by the activity while it copies, from its copy thread.
pub fn copy_progress(game: String, done: u64, total: u64, file: String) {
    *copy_slot() = Some((game, Copying::Running { done, total, file }));
}

/// Called by the activity when a copy ends.
pub fn copy_finished(game: String, result: Result<PathBuf, String>) {
    *copy_slot() = Some((game, Copying::Done(result)));
}

/// The copy as it stands. A finished one is given once.
pub(crate) fn copying() -> Option<(String, Copying)> {
    let mut slot = copy_slot();
    match &*slot {
        Some((_, Copying::Done(_))) => slot.take(),
        other => other.clone(),
    }
}

/// The size the activity gave the game's surface, in pixels, and that size
/// as a share of the screen's.
static SURFACE: Mutex<Option<(UVec2, f32)>> = Mutex::new(None);

/// Called by the activity before the game starts. A zero size means the
/// surface has the screen's own size.
pub fn set_surface(width: u32, height: u32, scale: f32) {
    let surface = (width > 0 && height > 0).then(|| (UVec2::new(width, height), scale));
    *SURFACE.lock().unwrap_or_else(PoisonError::into_inner) = surface;
}

/// Keeps the window at the surface's size. The window's scale factor shrinks
/// by the same share as the surface, so menus and text keep their size on the
/// screen.
pub(crate) fn fit_surface(mut windows: Query<&mut Window, With<bevy::window::PrimaryWindow>>) {
    let Some((size, scale)) = *SURFACE.lock().unwrap_or_else(PoisonError::into_inner) else {
        return;
    };
    let Ok(mut window) = windows.single_mut() else {
        return;
    };
    let factor = window.resolution.base_scale_factor() * scale;
    if window.resolution.scale_factor_override() != Some(factor) {
        window.resolution.set_scale_factor_override(Some(factor));
        info!(target: "android", width = size.x, height = size.y, factor, "drawing below the screen's size");
    }
    if window.resolution.physical_size() != size {
        window.resolution.set_physical_resolution(size.x, size.y);
    }
}

/// Runs `call` with the activity, on the calling thread.
fn with_activity(
    call: impl FnOnce(&mut Env, &JObject) -> jni::errors::Result<()>,
) -> Result<(), String> {
    let app = bevy::android::ANDROID_APP
        .get()
        .ok_or("there is no Android app")?;
    // SAFETY: the pointer is the process's Java VM, which outlives the app.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| -> jni::errors::Result<()> {
        // SAFETY: the activity's global reference, which the app holds for
        // as long as it runs. The wrapper does not delete it.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr() as _) };
        call(env, &activity)
    })
    .map_err(|error| error.to_string())
}

/// Ends this process and starts the app again, which is Android's version of
/// the desktop's restart into the menu. Does not return when it works.
pub(crate) fn restart(back_to_menu: bool, notice: Option<&str>) -> std::io::Error {
    let result = with_activity(|env, activity| {
        let notice = JString::new(env, notice.unwrap_or(""))?;
        env.call_method(
            activity,
            jni_str!("restartApp"),
            jni_sig!("(ZLjava/lang/String;)V"),
            &[JValue::Bool(back_to_menu), JValue::Object(&notice)],
        )?;
        Ok(())
    });
    match result {
        // The activity ends the process from another one, so wait for it.
        Ok(()) => loop {
            std::thread::park();
        },
        Err(error) => std::io::Error::other(error),
    }
}

/// Calls a method of the activity that takes one string.
fn tell(method: &'static jni::strings::JNIStr, value: &str) {
    let result = with_activity(|env, activity| {
        let value = JString::new(env, value)?;
        env.call_method(
            activity,
            method,
            jni_sig!("(Ljava/lang/String;)V"),
            &[JValue::Object(&value)],
        )?;
        Ok(())
    });
    if let Err(error) = result {
        warn!(target: "android", %error, "the activity refused a call");
    }
}

/// Opens the system's folder picker for `game`. The activity then copies the
/// folder and reports through `copy_progress` and `copy_finished`.
pub(crate) fn pick_game(game: &str) {
    tell(jni_str!("pickGame"), game);
}

/// Opens `url` in the browser.
pub(crate) fn open_url(url: &str) {
    tell(jni_str!("openUrl"), url);
}

/// The app's run, from `android_main`: what `kjk` with no arguments does on
/// a desktop. `back_to_menu` and `notice` are what the run before this one
/// asked the next to be told (`restart`).
///
/// The caller has set `KJK_HOME`, `KJK_STORE` and `KJK_GAMES`.
pub fn run(back_to_menu: bool, notice: Option<String>) {
    crate::launch_times::start();
    crate::settings::fix_session_collision();
    crate::installs::warm(&crate::discover());
    crate::runtime::open_screens_default();
    if back_to_menu {
        crate::session_flow::came_back();
    }
    if let Some(notice) = notice {
        crate::session_flow::notice_at_start(notice);
    }
    let scene = if !back_to_menu && crate::setup::needed(&crate::discover()) {
        Scene::Setup { start: false }
    } else {
        Scene::Empty
    };
    // `KJK_CMDS` is the desktop's `--cmds`: it repeats a scene on a device
    // to measure it.
    let script = std::env::var("KJK_CMDS").unwrap_or_default();
    let commands = console::parse(&script).unwrap_or_else(|error| {
        warn!(target: "android", %error, "KJK_CMDS is not run");
        Vec::new()
    });
    crate::runtime::run(RunOptions {
        commands,
        script,
        headless: false,
        size: crate::scene::HEADLESS_SIZE,
        games: Box::new(|| crate::games_manifest(&crate::discover())),
        scene,
    });
    if crate::setup::finished() {
        let error = crate::setup::restart();
        error!(target: "android", %error, "on to the main menu");
    }
    if crate::session_flow::to_menu() {
        let error = crate::session_flow::restart_into_menu();
        error!(target: "android", %error, "back to the main menu");
    }
}
