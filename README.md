# WinLoaf Notch

A notch for the top of your Windows 11 screen: music, notifications, quick controls, a calendar with reminders and more. It is a widget for [Seelen UI](https://github.com/eythaann/Seelen-UI), written in Rust.

![Controls](docs/controls.png)

| Music | Calendar | Shortcuts |
| --- | --- | --- |
| ![Music](docs/music.png) | ![Calendar](docs/calendar.png) | ![Shortcuts](docs/shortcuts.png) |

The pictures show made-up data.

## What it does

- **Music:** what plays, with cover, buttons, a time bar and volume. The closed notch moves to the beat.
- **Notifications:** new messages come out of the notch. Their text stays hidden until you press "Show text". Programs that allow it can be answered from there.
- **Controls:** brightness, volume, Wi-Fi, Bluetooth, night light, Do not disturb, microphone, dark mode, lock and power.
- **Mixer:** the volume of every program, and what it plays through.
- **System:** processor, graphics card, memory and network.
- **Tray, Clipboard, Capture and Timer:** the tray icons, your last copies with pictures, screenshots and recordings, a countdown.
- **Calendar:** click the date. A note that has a time in it, like "3pm Dentist", rings at that time.
- **Shortcuts:** choose your own keys in the notch. They also show when you point at a button.

It tucks itself away when a window is under it, and comes back when the pointer touches the top of the screen. Colors and behavior are in its settings, behind the gear.

## Installing it

**[Download the installer](https://github.com/LoafHosts/WinLoaf/releases/latest/download/WinLoaf-Notch-Setup.exe)** and open it. It is one file, and all you need besides it is Windows 11. It lists what it is going to do and waits for your yes:

1. Downloads Seelen UI 2.9.0 from its official GitHub page and checks the file, only if you do not have it. Seelen UI replaces the Windows taskbar with its own dock and starts with Windows.
2. Deletes an older copy of the notch, if there is one.
3. Adds the notch and turns it on.
4. Turns off Seelen UI's own top bar and its pop-ups for volume, brightness, music and messages, because the notch has them.
5. Runs a small helper beside the notch.
6. Turns off other programs' pop-ups in the corner while the notch runs. Windows' own warnings stay.

**The first time you are asked two things, please say yes to both:**

- Windows asks for an administrator's permission. Seelen UI has a service that needs it.
- Seelen UI asks if WinLoaf Notch may open files. The notch starts its helper that way.

Your Seelen UI settings are saved first. Open the installer again to update or remove the notch. Removing puts the settings and pop-ups back.

The installer is not signed, so Windows may say "Windows protected your PC". Choose "More info", then "Run anyway". The checksum of every version is on its [release page](https://github.com/LoafHosts/WinLoaf/releases).

### If something does not work

| What you see | What to do |
| --- | --- |
| "Seelen UI Service not running" | Press OK, open Seelen UI from the Start menu again, and say yes when Windows asks for permission |
| Night light says "Unavailable", shortcuts do nothing | The helper is not running. Open Seelen UI's settings, go to Security, and let WinLoaf Notch open files |
| The notch has no keyboard tab | An old version is running. Download the installer again and choose Update |

## Privacy

- The notch and its helper send nothing anywhere. Seelen UI itself sends anonymous usage numbers to its makers.
- The helper listens on `127.0.0.1` only. It answers the right web origin with a key that every install makes anew. That keeps out web pages, not a program that can read your files anyway.
- No keyboard is watched. The volume keys and your shortcuts are claimed with Windows' own function for that (`RegisterHotKey`).
- The beat comes from Windows' loudness meter. No sound is recorded.
- Seelen UI saves everything you copy, passwords too. The notch erases those copies until you press "Keep my copies".
- Notes and reminders stay in the widget's own storage on your PC.

## Building it yourself

Only for changing the notch. To use it, the installer above is enough.

You need [Rust](https://rustup.rs) with the Visual Studio build tools, and PowerShell 7. `rust-toolchain.toml` picks the version.

```powershell
scripts\build-notch.ps1            # builds the notch and its helper
scripts\build-notch.ps1 -Install   # also puts them into Seelen UI, which restarts
scripts\build-notch.ps1 -Package   # also makes notch\dist\WinLoaf Notch Setup.exe
```

`notch\dist\preview.html` shows the notch in a browser with made-up data. Build the notch once before testing the installer, which carries the built files.

```powershell
cargo test --manifest-path notch\Cargo.toml
cargo test --manifest-path notch\helper\Cargo.toml
cargo test --manifest-path notch\setup\Cargo.toml
```

## How it is made

| Part | What it is |
| --- | --- |
| `notch/src` | The notch. Rust, compiled to WebAssembly. It makes every decision and writes the page |
| `notch/web` | The page: styles, the settings, and a loader that passes messages along, paints and makes the small pictures |
| `notch/helper` | A small Rust program for what a page inside Seelen UI may not do: volume keys, shortcuts, night light, message buttons, pop-ups, Snipping Tool's folders |
| `notch/setup` | The installer, Rust as well |

Every change on `main` is built and installed on a clean Windows without Seelen UI (`.github/workflows/fresh-install.yml`), once with a yes and once with a no to Seelen UI's question.

What to know before changing it:

- **First start.** Seelen UI gives its service one second to appear after Windows asked for permission, then it gives up. So the installer starts the service itself, in front of its own window, and waits for it. Explorer's list of programs (`shell:AppsFolder`) may not have a new program yet and reports no failure, so Seelen UI is started by its id.
- **The helper** is started with Seelen UI's `open_file`, which asks the user once. The installer waits for the helper and says so if it does not come. It does not answer the question for anybody.

- **Night light.** What the Store version of Seelen UI 2.9.0 writes for it ends up in a private copy that Windows never reads ([issue 2158](https://github.com/eythaann/Seelen-UI/issues/2158)). The helper is outside that package and writes the real one. Windows skips a record that is not newer than the last and counts in seconds, so each one is stamped at least a second later. Without the helper the button says "Unavailable".
- **Switches** show a press at once. The next change is sent when Windows has confirmed the one before, so fast presses cannot overtake each other, and the last one stays.
- **Pop-ups.** What every program had before is kept in `HKCU\Software\WinLoaf\PopUps`, so it also comes back after a crash.
- **Copied pictures** never reach the Rust part, because WebAssembly memory does not shrink again. Rows get a small picture, the whole one is only opened under the pointer, and all are let go with the tab.
- **Two copies** of the notch in Seelen UI's `widgets` folder are both loaded, and which one wins is chance. The installer removes the older one.
- **Restarting Seelen UI.** Its service ends a moment later than Seelen UI itself. Started too early, it runs without one and the Windows key and Alt+Tab fall back to Windows' own. The installer waits for both.
- **SteelSeries Sonar** keeps Windows' own volume at 100 and has another one. While it is the output, the keys and the notch move Sonar's.
- **Drawing.** Anything that glides all day redraws the screen as often as it can. Bars that step 16 times a second cost almost nothing.

## License

[MIT](LICENSE). Seelen UI is a separate project under the AGPL-3.0. It is not part of this repository, the installer downloads it from its makers.

---

Made by BradfordLH 🍞

<sub>With AI</sub>
