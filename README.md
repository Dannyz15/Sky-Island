<p align="center">
  <img src="assets/logo.png" alt="Sky Island logo" width="160">
</p>

<h1 align="center">Sky Island</h1>

<p align="center">
  <b>A notch for the top of your Windows screen.</b><br>
  Like the Dynamic Island on the iPhone, but for Windows.
</p>

<p align="center">
  <a href="https://apps.microsoft.com/detail/9NB2G6D5MQPL"><img src="https://get.microsoft.com/images/en-us%20dark.svg" width="180" alt="Get it from Microsoft"></a>
  <a href="https://github.com/Dannyz15/Sky-Island/releases/latest"><img src="assets/badge-github.svg" width="180" alt="Download from GitHub"></a>
</p>

<p align="center">
  <img src="https://img.shields.io/github/v/release/Dannyz15/Sky-Island?label=release&color=3D5FE0" alt="Latest release">
  <img src="https://img.shields.io/github/downloads/Dannyz15/Sky-Island/total?color=3D5FE0" alt="Downloads">
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D6" alt="Windows 10 and 11">
  <img src="https://img.shields.io/badge/built%20with-Rust-DEA584" alt="Built with Rust">
  <img src="https://img.shields.io/badge/license-MIT-3D5FE0" alt="MIT license">
</p>

<p align="center">
  <a href="#tabs">Tabs</a> ·
  <a href="#installation">Installation</a> ·
  <a href="#using-it">Using it</a> ·
  <a href="#questions">Questions</a> ·
  <a href="#privacy">Privacy</a> ·
  <a href="#known-limitations">Limitations</a> ·
  <a href="#building-from-source">Building</a>
</p>

---

<div align="center">
<table>
  <tr>
    <td align="center"><img src="assets/screenshots/closed.png" alt="The closed notch showing the clock" width="172"><br><sub>Closed</sub></td>
    <td align="center"><img src="assets/screenshots/closed-playing.png" alt="The closed notch while a song plays: a small constellation, the name of the song and the clock" width="239"><br><sub>A song playing</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="assets/screenshots/closed-eyes.png" alt="The closed notch with glowing eyes" width="172"><br><sub>Eyes</sub></td>
    <td align="center"><img src="assets/screenshots/music.png" alt="The Music tab: the song as a line of stars that light up as it plays" width="320"><br><sub>Music</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="assets/screenshots/stats.png" alt="The Stats tab" width="320"><br><sub>Stats</sub></td>
    <td align="center"><img src="assets/screenshots/timer.png" alt="The Timer tab during a Focus round" width="320"><br><sub>Timer</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="assets/screenshots/calendar.png" alt="The Calendar tab" width="320"><br><sub>Calendar</sub></td>
    <td align="center"><img src="assets/screenshots/clipboard.png" alt="Searching in the Clipboard tab" width="320"><br><sub>Clipboard</sub></td>
  </tr>
  <tr>
    <td align="center" colspan="2"><img src="assets/screenshots/settings.png" alt="The Appearance page in Settings" width="600"><br><sub>Settings</sub></td>
  </tr>
</table>
</div>

## Tabs

| Tab | What it does |
|---|---|
| 🎵 **Music** | Now playing, with each song drawn as its own constellation that lights up as it plays (drag along the stars to jump), controls, synced lyrics and a volume slider. |
| ⏱️ **Timer** | Countdown to the exact second, with an alarm. **Focus** repeats work and break times by itself (25 and 5 minutes to start with), with a sound at each change. |
| 💧 **Water** | Daily glass counter with optional reminders. |
| 🌤️ **Weather** | Now and the next five days for your city. |
| 🕌 **Prayer** | Today's prayer times, a countdown and the Hijri date. In Malaysia they are JAKIM's official times for your zone. |
| 📊 **Stats** | Gauges for the processor, memory and each graphics chip, a live graph, network speed and every drive. |
| 📂 **Shelf** | Park files by dragging them in; drag them out later. |
| ✅ **To-do** | Tasks with reminders. Deleted one by mistake? **Undo** brings it back within 6 seconds. |
| 📅 **Calendar** | Month or week view with your tasks. |
| 📋 **Clipboard** | History of text and pictures; search the text you copied, or pin it to keep it. |

Every tab can be switched off in Settings > Tabs. Weather and Prayer need your city (Settings > Weather & Prayer).

## Installation

**Requirements:** Windows 10 or 11 (64-bit). The setup is about 4 MB and needs no administrator rights.

**From the Microsoft Store:** get [Sky Island](https://apps.microsoft.com/detail/9NB2G6D5MQPL) there. The Store installs it, keeps it up to date and removes it. In this version there is no **Check for updates**, and **Start with Windows** is a Windows startup task (also listed in Task Manager > Startup apps).

**From GitHub:**

1. Download `Sky-Island-Setup-<version>.exe` from the [Releases page](https://github.com/Dannyz15/Sky-Island/releases).
2. Run it. It installs for your user only.
3. The notch appears at the top of the screen, and a tray icon appears near the clock.

There is also `Sky-Island-<version>.msi`, for people and companies that use Windows Installer packages. It installs for all users and needs an administrator. Use one or the other, not both.

To update, run a newer setup (or .msi), or use **Check for updates** in Settings > About, which downloads the same kind you installed with. Your data is kept. To uninstall, use Windows Settings > Apps.

## Using it

Hover over the notch at the top edge of your screen to open it. Move away and it closes. It also pops up briefly when something changes on your PC, such as the volume or the battery.

Choose its shape in Settings > Appearance > **Notch look**, joined to the top of the screen (Classic) or a pill floating just below it, and what it is made of in **Glass**: no glass, clear or smoky liquid glass that shows, blurred, what is behind it, or black glass. **Transparency** and **Frost** set how see-through the glass is and how blurred what shows through it is.

Closed, the notch shows the clock, or a pair of blinking eyes in one of nineteen styles. While a song plays it also shows the song's name and a small constellation that lights up as the song goes on, with a light that swells and fades with the real loudness of the music. Choose the look in Settings > Closed notch.

## Questions

<details>
<summary>Windows shows a warning when I run the setup.</summary>

The setup is not code-signed, so Windows may show "Windows protected your PC". Click **More info**, then **Run anyway**. If Smart App Control blocks it completely (error 4551), turn Smart App Control off in Windows Security.

A program that is not signed and is new to Windows can also be flagged by mistake by Microsoft Defender or another antivirus (a false positive). If that happens, open Windows Security > Protection history, allow the file, and you can tell Microsoft it is safe at the [file submission page](https://www.microsoft.com/en-us/wdsi/filesubmission) (choose that you are the developer or that the detection is incorrect). The whole source code is public, so you can also build the program yourself (see Building from source).
</details>

<details>
<summary>The notch disappeared.</summary>

It hides while a full-screen app, such as a game or a video, is on the same screen (Settings > Behaviour > **Hide in full screen**). **Auto-hide notch** in the same page slides it away when you are not using it: move the mouse to the top edge to bring it back.
</details>

<details>
<summary>Weather and Prayer ask for a city.</summary>

Open Settings > Weather & Prayer, type your city and press Enter, or press **Detect my location**.
</details>

<details>
<summary>I want the notch on another screen.</summary>

Settings > Behaviour > **Show on**: it shows a small map of the screens that are connected, so click the one you want (the number is the one on the map), **All** to have the notch follow the mouse to the top edge of whichever screen you use, or **Every** to keep a closed notch on each screen at once (the one you point at opens).
</details>

<details>
<summary>How do I change the eyes, or turn off the stars and the light?</summary>

Settings > Closed notch. **Eye style** is a grid of nineteen styles; pick one to see it on the notch. **Show music** turns the stars and the song's name off, or you can keep them and switch off **Pulsing light** (the light round the stars) or **Edge glow** (the line along the notch). **Light follows the sound** makes the light listen to the sound your PC plays; switched off, it moves to a made-up beat.
</details>

<details>
<summary>How do I change how loud a reminder is, or use my own sound?</summary>

Settings > Timer & Sounds. **Sounds** turns the chimes on or off and **Master volume** scales all of them. The timer, the to-do reminders, the water reminders and the prayer times each have their own **Volume** and a **Sound** button for a file of your own (`.wav`, `.mp3`, `.m4a`, `.wma` or `.aac`). The timer alarm also has **Repeat every** and **Ring for**.
</details>

<details>
<summary>Where is my data, and how do I start over?</summary>

In `%APPDATA%\Sky-Island`. Settings > About has **Open data folder** and **Reset to defaults**.
</details>

<details>
<summary>Sky Island closed by itself.</summary>

When the app hits an error it cannot recover from, it writes a report to `crash.log` in the data folder (Settings > About > **Open data folder**): the version, the time, what went wrong and where. If you open an issue, please attach that file. A new report is added at the end of the file; the oldest are dropped when the file passes 64 KB.
</details>

Found a bug or have an idea? [Open an issue](https://github.com/Dannyz15/Sky-Island/issues). For a security problem, please report it privately instead (see [SECURITY.md](SECURITY.md)).

## Privacy

Your data stays on your computer. There are no accounts and no tracking. The full policy is in [PRIVACY.md](PRIVACY.md).

<details>
<summary>What is stored and what is sent</summary>

Everything is saved in `%APPDATA%\Sky-Island`. The clipboard history is kept in memory only, except text you pin (up to 10).

Network requests, and why:

- **Weather:** Open-Meteo, with your city's coordinates.
- **Prayer times:** Aladhan, with your city's coordinates. In Malaysia, JAKIM's e-Solat is asked instead, with only the code of your zone (for example SGR01).
- **Your city** (only when you type it and press Enter): OpenStreetMap's Nominatim, with the name you typed.
- **Detect my location** (only when you press it): Windows Location, then OpenStreetMap's Nominatim to name the place. The position is rounded to about a kilometre first, so it is never more exact than your area, and that is also all that is saved and sent for the weather and prayer times. If Windows Location is off, ipwho.is is asked instead and sees your IP address.
- **Lyrics:** LRCLIB, with the title, artist and length of what plays, also from a browser tab. Switch it off with **Find lyrics online** in Settings > Music; then only lyrics already saved on this PC show.
- **Updates:** GitHub, to look for a newer version at start and every 6 hours (switch off in Settings > Notices). Nothing is downloaded until you press Download.

**Sound:** while a song plays and its light moves on the closed notch, Sky Island listens to the sound your PC sends to the speakers or headphones (Windows calls it loopback) to make the light follow the music. It only measures how loud each pitch is, about 45 times a second. Nothing is recorded, saved or sent, the microphone is not used, and it stops a moment after the light goes away. Switch it off with **Light follows the sound** in Settings > Closed notch. It hears everything the PC plays, not only the song.

**Glass:** with Clear or Smoky glass, Sky Island copies the part of the screen right around the notch a few times a second (up to about fifteen while the notch is moving), to show it blurred through the glass. The copy is kept in memory only; it is never saved or sent. Nothing is copied with Black glass or no glass.

To show Caps Lock and Num Lock notices, a Windows keyboard hook checks only whether one of those two keys was pressed. It never records or sends what you type. **Start with Windows** adds one startup entry under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. The Microsoft Store version never looks for updates on GitHub (the Store updates it), and its **Start with Windows** uses a Windows startup task instead of that entry.
</details>

## Known limitations

- Windows only.
- Brightness notices work only on laptop screens whose driver reports the brightness.
- Lyrics depend on what LRCLIB has.
- Song titles and lyrics in Korean, Japanese, Chinese, Thai, Hindi and other scripts are drawn with the fonts Windows already has, so a script needs its Windows font. Emoji are drawn in one colour.
- The light on the closed notch follows all the sound the PC plays, not only the song, so a video or a notification moves it too. Some players that take the sound device for themselves (exclusive mode) cannot be listened to, and then the light moves to a made-up beat.
- Weather and prayer times need an internet connection to refresh; the last ones are kept for offline use.

## Building from source

You need:

- Windows 10 or 11 (64-bit).
- [Rust](https://rustup.rs/) through rustup. The exact compiler version is set in `rust-toolchain.toml`, and rustup installs it by itself the first time you run `cargo` in the project.
- The Visual Studio Build Tools with the **Desktop development with C++** workload (the linker and the Windows SDK, which also puts the icon and version information into the exe).
- To make the installers only: [cargo-packager](https://github.com/crabnebula-dev/cargo-packager) (`cargo install cargo-packager --version 0.11.8 --locked`). It downloads the NSIS and WiX tools it needs by itself.

```
git clone https://github.com/Dannyz15/Sky-Island.git
cd Sky-Island
cargo run --release
```

`cargo build --release` leaves the program at `target\release\sky-island.exe`. It runs as it is, with no installer.

| To do this | Run |
|---|---|
| Run the tests | `cargo test` |
| Check the code the way the project's CI does | `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` |
| Format the code (one style for everything, set in `rustfmt.toml`) | `cargo fmt` |
| Check the crates for known problems, licences and sources | `cargo install cargo-deny --locked`, then `cargo deny check` (settings in `deny.toml`) |
| Make the Windows setup and Windows Installer package, `dist\Sky-Island-Setup-<version>.exe` and `dist\Sky-Island-<version>.msi` | `powershell -ExecutionPolicy Bypass -File scripts\package.ps1` (the CI job "Windows packages" does the same and adds the SHA-256 files) |
| Make the Linux packages (AppImage, .deb, Pacman), on Linux | `bash scripts/package-linux.sh` (the CI job "Linux packages" does the same and adds the SHA-256 files) |
| Make the Microsoft Store package, `dist\Sky-Island-<version>.0.msix` (unsigned; the Store signs it) | `powershell -ExecutionPolicy Bypass -File scripts\package-store.ps1` (the CI job "Windows packages" makes it too) |

To try a build without touching your own settings, shelf and to-do list, start it with another data folder: in a terminal run `set APPDATA=C:\temp\sky-test` and then the program. Its data goes in `C:\temp\sky-test\Sky-Island`, and it can run next to the copy you normally use.

The version number is in two places that must match, `Cargo.toml` and `Packager.toml`; CI checks this. The app's update check offers `Sky-Island-Setup-<version>.exe`, or `Sky-Island-<version>.msi` to a copy that was installed with the .msi, so attach both to a release.

## License

Released under the [MIT License](LICENSE). The crates and the font (Italiana, SIL Open Font License) it is built with, and their licences, are listed in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt) (Windows) and [THIRD-PARTY-LICENSES-linux.txt](THIRD-PARTY-LICENSES-linux.txt) (Linux).
