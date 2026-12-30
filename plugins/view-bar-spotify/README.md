<h1 align="center">YouTube Music bar</h1>

<p align="center">A now-playing widget for YouTube Music that lives inside the <a href="https://github.com/HuhDept/WinRust">WinRust</a> taskbar.</p>

<p align="center"><img src="docs/demo.gif" alt="The widget opening in the taskbar, showing the preview card, changing track, seeking, changing volume and switching styles"></p>

> [!IMPORTANT]
> This is a mod for WinRust, not a standalone app. **[WinRust](https://github.com/HuhDept/WinRust) must be installed.**
>
> It is View Bar Spotify by [jefimdev](https://github.com/jefimdev), changed in this fork for YouTube Music. The files keep their names.

## Features

- Appears when music starts and leaves after 30 seconds of silence (adjustable).
- Play, pause, skip, seek, shuffle and repeat.
- Volume control for the player only, not for the whole system.
- Matches your WinRust style, colors and font, or uses a Glass look.
- Takes its accent color from the album art.
- Works on up to four monitors and shrinks when the bar runs out of room.
- YouTube Music comes first: its web app installed from Edge or Chrome, or a desktop client. Then come browsers, then other media players.
- English, Portuguese and Turkish, chosen like WinRust's own language.
- Optional 3D backdrop: a player on your desktop, behind the windows.

<p align="center"><img src="docs/preview.png" alt="Preview card with album art, track details and playback controls"></p>

| Match the bar | Glass | Compact |
|:---:|:---:|:---:|
| <img src="docs/style-bar.png" width="228" alt="Widget in the bar's own style"> | <img src="docs/style-glass.png" width="228" alt="Widget in the Glass style"> | <img src="docs/style-compact.png" width="228" alt="Widget in compact mode"> |

## Requirements

- [WinRust](https://github.com/HuhDept/WinRust) with **topbar** and **rust-search**. The 3D backdrop also needs **rust-explorer**, which provides the WinRust desktop.
- Windows 11 x64. Windows 10 (version 2004 or later) should work but is untested.

## Install

WinRust's installer puts it in place together with **topbar**. The releases of the original repository are the Spotify version.

WinRust starts the widget every time you sign in. To open or close it yourself, press `Win+R` or use any terminal:

| Command | Result |
|---|---|
| `viewbar` | Open the widget and, if enabled, the backdrop |
| `viewbar off` | Close everything |

<details>
<summary>Build it yourself</summary>

Clone this repository and run `install.ps1`. Without a ready `app` folder it builds from `src`, which needs [Rust](https://rustup.rs) with the Visual Studio C++ build tools, and an internet connection for a few packages from crates.io. `cargo test` runs the tests, `pack.ps1` makes the release zip and `fx/compilar.sh` rebuilds the effects after a change in `fx/fundo.hlsl` (needs the Windows SDK).

</details>

## Usage

| Action | Result |
|---|---|
| Hover | Open the preview card |
| Scroll | Change the player volume |
| Click the progress line | Seek |
| Click the cover or title | Bring the player's window forward; if YouTube Music or a browser has none, open music.youtube.com |
| Drag | Move the widget along the bar |
| Right-click | Settings |

| Shortcut | Result |
|---|---|
| `Ctrl+Alt+S` | Show or hide the widget |
| Not assigned by default | Player volume (optional shortcuts) |

Volume shortcuts are opt-in so the widget does not reserve editor shortcuts such as Ctrl+Alt+Up/Down. Scrolling still changes the player volume. To customize or enable a shortcut, add the desired lines to `%LOCALAPPDATA%\WinRust\spotify-widget\settings.ini` (create the file if it is not there) and restart the widget. Existing explicitly configured shortcuts still work. For example:

```ini
hotkey_toggle=Ctrl+Alt+S
hotkey_volume_up=Ctrl+Alt+Up
hotkey_volume_down=Ctrl+Alt+Down
```

The widget's **Keyboard shortcuts** menu option disables all its global shortcuts.

## 3D backdrop

<p align="center"><img src="docs/backdrop.jpg" alt="3D player on the desktop with the track title in glossy 3D letters, a ring of text around it, album art and controls"></p>

Right-click the widget and choose **3D backdrop**: calm, strong, still (no motion) or off (the default). **Background** and **Title effect** are in the same menu.

- Buttons, seeking and scroll for volume work right on the desktop. Drag an empty part of the panel to move it.
- The track title gets a neon, flame or glossy effect that glows with the volume of the music. Choose one, a new one every track, or none.
- **Customize…**, also opened by right-clicking the panel, sets sizes, positions, colors, opacity, picture fit, blur, ring text, spheres and clock. Changes show right away.
- Pick what is behind it: scenery, your own picture, the album art in motion or your original background. Your Windows wallpaper setting is never changed.
- While it is on, the widget on the primary taskbar stays in compact mode and opens on hover.
- It shows on the primary monitor and stops drawing while windows cover the desktop.

## How it works

WinRust script mods can only show a line of text on the bar. This mod is a WinRust command mod ([`view-bar-spotify.txt`](view-bar-spotify.txt)) that starts a small program written in Rust, which draws the widget over the bar with Direct2D. The 3D backdrop is drawn by the graphics card with Direct3D 11.

Track details come from the Windows media controls, so no login is needed. To avoid covering your icons, the widget looks at the taskbar area of the screen while it is visible. The 3D backdrop is a second process inside the WinRust desktop, started only when you turn it on. For the glow it reads the player's volume meter; no sound is recorded.

The program itself never goes online. It saves only its own settings and a small `errors.log` with error types and no track names.

## Known limits

- Windows only says which browser plays, not which page: with YouTube Music in a normal tab, the widget shows whatever that browser plays. Install the web app to keep them apart.
- Volume by scrolling changes the whole browser, also with the web app.
- The bar must be horizontal and visible: the widget does not appear on vertical or auto-hidden bars, or over full-screen programs. On some WinRust styles, such as Oxid, it shows only the cover.
- Tested on one computer: Windows 11, 1920×1080 at 100% scale, with the Spotify version. Other scales, monitor layouts and languages are supported but were only simulated.
- Some players, such as Apple Music and TIDAL, may not support volume by scrolling or opening from the widget.
- On keyboards where `AltGr+S` types a character, the first shortcut is `Ctrl+Alt+Home` instead.

If something goes wrong, open an issue with `%LOCALAPPDATA%\WinRust\spotify-widget\errors.log`.

## Uninstall

WinRust's installer removes it together with **topbar**, the widget's settings included.

## Credits

- **[WinRust](https://github.com/HuhDept/WinRust)** by [HuhDept](https://github.com/HuhDept) and its contributors: the taskbar and mod system this project depends on, and the source of the color palettes used to match the bar.
- **View Bar Spotify** by [jefimdev](https://github.com/jefimdev).

This is an independent project, not affiliated with or endorsed by WinRust, Google or Spotify. YouTube Music is a trademark of Google LLC, Spotify of Spotify AB. The tracks and artwork in the images are fictional.
