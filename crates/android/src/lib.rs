//! The library the Android app loads (docs/ANDROID.md). `android_main` is
//! where `android-activity` starts the game, on a thread of its own. The
//! `Java_…` functions are the native methods of `com.kjk.android.Native`
//! (`android/`), which the activity calls on Java's main thread.

#![cfg(target_os = "android")]

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::PoisonError;

use bevy::android::android_activity::AndroidApp;
use gilrs_core::android::{Input, Motion, push};
use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jfloat, jint, jlong};
use jni::{Env, EnvUnowned};

/// What the run before this one asked this one to be told: whether it is a
/// return to the menu, and a notice to show there.
static START: Mutex<(bool, Option<String>)> = Mutex::new((false, None));

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    let (Some(files), Some(external)) = (app.internal_data_path(), app.external_data_path()) else {
        bevy::log::error!("Android gave the app no folders to use");
        std::process::exit(1);
    };
    let overrides = external.join("kjk.env");
    set_folders(files, external);
    read_overrides(&overrides);
    let _ = bevy::android::ANDROID_APP.set(app);
    let (back_to_menu, notice) =
        std::mem::take(&mut *START.lock().unwrap_or_else(PoisonError::into_inner));
    kjk_game::android::run(back_to_menu, notice);
    // winit makes one event loop per process, and Android may call
    // `android_main` again in this one: end the process with the run.
    std::process::exit(0);
}

/// The environment the game reads its folders from. Settings and saves go to
/// the app's private storage. The imported data and the games go to its
/// folder on shared storage, which has room for them and which a computer
/// can reach over USB.
fn set_folders(files: PathBuf, external: PathBuf) {
    let folders = [
        ("HOME", files.clone()),
        ("KJK_HOME", files.join("kjk")),
        ("KJK_STORE", external.join("store")),
        ("KJK_GAMES", external.join("games")),
    ];
    for (name, folder) in folders {
        // SAFETY: set before the game starts a thread, and Java's threads
        // do not read the environment through Rust.
        unsafe { std::env::set_var(name, folder) };
    }
    // Ray tracing is off on handhelds. SAFETY: as above.
    unsafe { std::env::set_var("KJK_RAYS", "off") };
    // What is written under the working folder goes to private storage.
    if let Err(error) = std::env::set_current_dir(&files) {
        bevy::log::warn!("cannot work in {}: {error}", files.display());
    }
}

/// Sets the `KJK_*` and `WGPU_*` variables listed in `file`, one `NAME=value`
/// per line. A computer can write the file over USB, so a switch can be tried
/// on the device without a new build. The file is optional.
fn read_overrides(file: &std::path::Path) {
    let Ok(text) = std::fs::read_to_string(file) else {
        return;
    };
    for line in text.lines().map(str::trim) {
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        let name = name.trim();
        if name.starts_with("KJK_") || name.starts_with("WGPU_") {
            // SAFETY: as in `set_folders`.
            unsafe { std::env::set_var(name, value.trim()) };
        }
    }
}

/// Runs a native method's body, throwing into Java what goes wrong.
fn native(mut env: EnvUnowned, body: impl FnOnce(&mut Env) -> jni::errors::Result<()>) {
    env.with_env(body).resolve::<ThrowRuntimeExAndDefault>();
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_kjk_android_Native_start<'local>(
    env: EnvUnowned<'local>,
    _class: JClass<'local>,
    back_to_menu: jboolean,
    notice: JString<'local>,
    width: jint,
    height: jint,
    scale: jfloat,
) {
    kjk_game::android::set_surface(width.max(0) as u32, height.max(0) as u32, scale);
    native(env, |env| {
        let notice = notice.try_to_string(env)?;
        *START.lock().unwrap_or_else(PoisonError::into_inner) =
            (back_to_menu, (!notice.is_empty()).then_some(notice));
        Ok(())
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_kjk_android_Native_deviceAdded<'local>(
    env: EnvUnowned<'local>,
    _class: JClass<'local>,
    device: jint,
    descriptor: JString<'local>,
    name: JString<'local>,
    vendor: jint,
    product: jint,
    trigger_axes: jboolean,
) {
    native(env, |env| {
        push(Input::Added {
            device,
            descriptor: descriptor.try_to_string(env)?,
            name: name.try_to_string(env)?,
            // USB ids are 16 bits.
            vendor: vendor as u16,
            product: product as u16,
            trigger_axes,
        });
        Ok(())
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_kjk_android_Native_deviceRemoved<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    device: jint,
) {
    push(Input::Removed { device });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_kjk_android_Native_key<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    device: jint,
    code: jint,
    down: jboolean,
) {
    push(Input::Key { device, code, down });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_kjk_android_Native_motion<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    device: jint,
    left_x: jfloat,
    left_y: jfloat,
    right_x: jfloat,
    right_y: jfloat,
    left_trigger: jfloat,
    right_trigger: jfloat,
    hat_x: jfloat,
    hat_y: jfloat,
) {
    push(Input::Motion {
        device,
        motion: Motion {
            left_x,
            left_y,
            right_x,
            right_y,
            left_trigger,
            right_trigger,
            hat_x,
            hat_y,
        },
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_kjk_android_Native_copyProgress<'local>(
    env: EnvUnowned<'local>,
    _class: JClass<'local>,
    game: JString<'local>,
    done: jlong,
    total: jlong,
    file: JString<'local>,
) {
    native(env, |env| {
        kjk_game::android::copy_progress(
            game.try_to_string(env)?,
            done.max(0) as u64,
            total.max(0) as u64,
            file.try_to_string(env)?,
        );
        Ok(())
    });
}

/// `error` is empty when the copy worked and `path` holds the game.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_kjk_android_Native_copyDone<'local>(
    env: EnvUnowned<'local>,
    _class: JClass<'local>,
    game: JString<'local>,
    path: JString<'local>,
    error: JString<'local>,
) {
    native(env, |env| {
        let error = error.try_to_string(env)?;
        let result = if error.is_empty() {
            Ok(PathBuf::from(path.try_to_string(env)?))
        } else {
            Err(error)
        };
        kjk_game::android::copy_finished(game.try_to_string(env)?, result);
        Ok(())
    });
}
