# Android

kjk builds as an Android app for handheld consoles that have a built-in
gamepad. It has been played on one device, an Anbernic RG556 (Unisoc T820,
Mali-G57, Android 14).

The app needs a 64-bit ARM device, Android 10 or newer, and Vulkan 1.1.
There is no OpenGL ES renderer.

## Building the APK

The build needs these tools:

- the Rust toolchain of `rust-toolchain.toml`, which includes the
  `aarch64-linux-android` target
- `cargo install cargo-ndk --locked`
- the Android SDK, with `platforms;android-36`, `build-tools;36.0.0` and
  `ndk;29.0.14206865`
- a JDK (version 21 works)

Set `ANDROID_HOME` to the SDK's folder and `JAVA_HOME` to the JDK's folder.
Then run:

```bash
cargo xtask android                      # the dist profile, as releases use
cargo xtask android --profile release    # a faster build for testing
adb install -r target/packages/kjk-android-arm64.apk
```

The APK is signed with the debug key. It can be installed by hand, but it
cannot go to a store.

## How it is put together

- `crates/android` is the library the app loads. It sets the folders the game
  reads and starts the game.
- `crates/game/src/android.rs` is what the game asks of the activity: to
  start the app again, to choose a game's folder and to open a web page.
- `android/` is the Gradle project. Its activity passes controller input to
  the game and copies the chosen game folders.
- `third_party/gilrs-core/src/platform/android/` reads that controller input,
  so the rest of the game sees an ordinary gamepad.

Android cannot start a program again from inside itself. Where the desktop
restarts kjk (after the setup, and on the way back to the main menu), the app
ends its process and starts a new one.

## Where files go

| What | Folder |
|---|---|
| Settings, saves and logs | the app's private storage, under `kjk/` |
| Imported data | `Android/data/com.kjk.android/files/store/` |
| The three games | `Android/data/com.kjk.android/files/games/` |

The player brings their own copies of the three games. On the setup screen,
**Locate...** opens Android's folder picker. kjk then copies the whole folder
into its own storage and shows the progress. The device needs free space for
the copy.

A player can also copy the games from a computer. Android may refuse `adb`
writes into the app's own folder, as it did on an Anbernic RG556 with
Android 14. Copy the games to an ordinary folder instead, and choose each one
with **Locate...**:

```bash
adb push "<KOTOR folder>/." /sdcard/kjk-games/kotor1/
```

The app then makes its own copy, so the device needs room for both until the
ordinary folder is deleted. The app also looks for folders named `kotor1`,
`kotor2` and `ja` in its own `games/` folder, for devices that allow the
copy there.

## What starts differently

A new settings file on Android has Classic lighting, no shadows, no grass, no
multisampling, a limit of 60 frames a second and text at 120%. Ray tracing is
off. The game reads its medium texture pack.

The game draws at 480 lines, and Android scales the picture up to the screen.

The game saves when the app goes to the background, because Android may close
it there. The save is named **Saved on leaving**. KOTOR and KOTOR 2 each have
their own, so it never replaces a quick save or an autosave. It is written only
while Autosave is on. Nothing is written during a fight, a conversation, a
movie or a loading screen.

Steam, WASM mods, DLSS and FSR are not in the Android build.

## Speed

Under Classic lighting with Shadows off, the walls and floors of rooms are drawn
by a small shader of their own (`simple_room` in `odyssey.wesl`). That shader
leaves out the light that lightsabers and blaster bolts throw on a room.
Turning Shadows on brings back the full shader.

These were measured in one room of Peragus on the RG556:

| Height drawn | Full shader | Small room shader |
|---|---|---|
| 480 | 38 frames a second | 62 frames a second |
| 720 | 20 frames a second | 44 frames a second |

Scenes with more characters have not been measured. Characters use the full
shader.

A file named `kjk.env` in `Android/data/com.kjk.android/files/` can set
`KJK_*` variables for testing, one `NAME=value` a line. `KJK_HEIGHT=720` draws
at 720 lines, and `KJK_SIMPLE_ROOMS=off` turns the small shader off.

## Watching a run

```bash
adb logcat | grep -E "kjk|wgpu|bevy|AndroidRuntime"
```

The line `render adapter backend=Vulkan adapter=…` names the graphics card.

## Mali graphics chips

These were found on an Anbernic RG556 (Mali-G57, driver r40):

- With 4x multisampling, the driver loses the graphics device on the main
  menu and the game ends. Do not turn it on in the graphics options.
- The driver refuses some memory requests that Vulkan says cannot fail. The
  repo's copy of `wgpu-hal` handles this (`third_party/README.md`).

A build made with `./gradlew assembleRelease -PkjkDebuggable` lets
`adb shell run-as com.kjk.android` read and change the app's settings
(`files/kjk/settings.json`) and logs.

## What does not work yet

- Typing text. Android shows its keyboard, but winit does not pass the typed
  text on. A new character can use the **Random** name button, and a new save
  is already named after the area.
- Controller rumble.
- An OpenGL ES renderer. The Mali-G57 of the RG556 gives a vertex shader no
  storage buffers under OpenGL ES, and the game's shaders need them.
