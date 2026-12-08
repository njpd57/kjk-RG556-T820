//! `cargo xtask android [--profile <name>]`: the Android APK (docs/ANDROID.md).
//! Builds `crates/android` for 64-bit ARM into the Gradle project's
//! `jniLibs`, has Gradle package it, and copies the APK to
//! `target/packages/`. The profile is `dist` unless named.
//!
//! It needs the Android SDK and NDK (`ANDROID_HOME`), a JDK (`JAVA_HOME` or
//! `javac` on the PATH) and `cargo-ndk`.

use std::path::Path;
use std::process::Command;

/// Android 10, the app's `minSdk` (`android/app/build.gradle`).
const PLATFORM: &str = "29";

pub fn run(args: &[String]) -> Result<(), String> {
    let profile = match args {
        [] => "dist",
        [flag, name] if flag == "--profile" => name,
        _ => return Err("usage: cargo xtask android [--profile <name>]".to_string()),
    };
    if std::env::var_os("ANDROID_HOME").is_none() {
        return Err("android: set ANDROID_HOME to the Android SDK's folder".to_string());
    }
    let root = crate::repo_root();
    let project = root.join("android");
    let libraries = project.join("app/src/main/jniLibs");
    // A library from an earlier build must not slip into this APK.
    if libraries.exists() {
        std::fs::remove_dir_all(&libraries)
            .map_err(|error| format!("android: {}: {error}", libraries.display()))?;
    }
    check(
        "cargo ndk (it installs with `cargo install cargo-ndk --locked`)",
        Command::new("cargo")
            .current_dir(&root)
            .args(["ndk", "-t", "arm64-v8a", "-P", PLATFORM, "-o"])
            .arg(&libraries)
            .args(["build", "-p", "android", "--profile", profile]),
    )?;
    let wrapper = if cfg!(windows) {
        "gradlew.bat"
    } else {
        "gradlew"
    };
    check(
        "gradlew",
        Command::new(project.join(wrapper))
            .current_dir(&project)
            .arg("assembleRelease"),
    )?;
    let apk = project.join("app/build/outputs/apk/release/app-release.apk");
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map_or_else(|| root.join("target"), |dir| root.join(dir));
    copy(&apk, &target.join("packages"))
}

fn check(what: &str, command: &mut Command) -> Result<(), String> {
    let status = command
        .status()
        .map_err(|error| format!("android: {what}: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("android: {what} failed"))
    }
}

fn copy(apk: &Path, packages: &Path) -> Result<(), String> {
    let to = packages.join("kjk-android-arm64.apk");
    std::fs::create_dir_all(packages)
        .and_then(|()| std::fs::copy(apk, &to))
        .map_err(|error| format!("android: {}: {error}", apk.display()))?;
    println!("android: {}", to.display());
    Ok(())
}
