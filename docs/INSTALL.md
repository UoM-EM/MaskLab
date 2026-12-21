# Installing MaskLab

MaskLab is built from source with the Rust toolchain. Building is one command once Rust is installed. The first build downloads the libraries MaskLab needs and takes a few minutes; later builds take seconds.

- [macOS](#macos)
- [Windows](#windows)
- [Linux](#linux)
- [Getting the code](#getting-the-code)
- [Where MaskLab keeps its settings](#where-masklab-keeps-its-settings)
- [Ready-built downloads](#ready-built-downloads)

---

## Getting the code

With git:

```
git clone https://github.com/UoM-EM/MaskLab.git
cd MaskLab
```

Or download the ZIP from the GitHub page (**Code → Download ZIP**) and unzip it.

To update later, run `git pull` in that folder (or download a fresh ZIP), then run the build command for your system again.

---

## macOS

Works on macOS 11 (Big Sur) or later, on Apple Silicon and Intel Macs.

### 1. Install Rust (once)

Open **Terminal** and run:

```
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Accept the default option, then **close Terminal and open a new window**. If macOS asks to install the *Command Line Developer Tools*, accept.

### 2. Build and install

In the MaskLab folder:

```
./install/macos.sh
```

This builds MaskLab and installs it into **/Applications** (or `~/Applications` if your account can't write to /Applications). Open it from Launchpad, Spotlight or Finder.

| Command | What it does |
|---|---|
| `./install/macos.sh` | build for this Mac and install into Applications |
| `./install/macos.sh universal` | one app that runs on both Apple Silicon and Intel Macs (useful for sharing) |
| `./install/macos.sh local` | build only; leaves `MaskLab.app` in the folder |

### Updating

Quit MaskLab (⌘Q), then run `git pull` and `./install/macos.sh` again. The script refuses to replace the app while it is running, so unsaved work can't be lost.

### Uninstalling

Delete `MaskLab.app` from Applications. To also remove settings and autosaves, delete `~/Library/Application Support/MaskLab`.

### Troubleshooting

- **"permission denied" running the script:** run `chmod +x install/*.sh` once.
- **Old icon still in the Dock:** macOS caches icons. It catches up after a while, or log out and back in.
- **App copied from someone else won't open ("unidentified developer"):** right-click the app → **Open** → **Open**. Apps you build yourself don't have this problem.

---

## Windows

Works on Windows 10 and 11 (64-bit).

### 1. Install Rust (once)

1. Go to <https://rustup.rs> and download **rustup-init.exe**.
2. Run it. If it offers to install the **Visual Studio C++ Build Tools**, accept. Rust needs them to build programs on Windows. This is a large download, but it's needed only once.
3. When it finishes, **open a new PowerShell or Command Prompt window**.

Optional but useful: install **Git for Windows** from <https://git-scm.com> to download and update the code with `git`.

### 2. Build and install

Either:

- **double-click `install\windows.bat`** in the MaskLab folder, or
- in PowerShell, in the MaskLab folder:
  ```
  powershell -ExecutionPolicy Bypass -File .\install\windows.ps1
  ```

This builds MaskLab, installs it for your user account into `%LOCALAPPDATA%\Programs\MaskLab`, and adds **MaskLab to the Start Menu**. No administrator rights are needed.

| Option | What it does |
|---|---|
| `-Desktop` | also put a shortcut on the desktop |
| `-Local` | build only (`target\release\masklab.exe`), don't install |

Example: `powershell -ExecutionPolicy Bypass -File .\install\windows.ps1 -Desktop`

### Updating

Close MaskLab, get the latest code (`git pull` or a fresh ZIP), and run `install\windows.bat` again. The script waits for you to close MaskLab before replacing it.

### Uninstalling

Delete the folder `%LOCALAPPDATA%\Programs\MaskLab` and the Start Menu shortcut (`%APPDATA%\Microsoft\Windows\Start Menu\Programs\MaskLab.lnk`). To also remove settings and autosaves, delete `%APPDATA%\MaskLab`. You can paste these paths into the File Explorer address bar.

### Troubleshooting

- **"running scripts is disabled on this system":** use `install\windows.bat`, or the full `powershell -ExecutionPolicy Bypass -File …` command above. Both allow the script for this run only.
- **`link.exe` not found / linker errors:** the C++ Build Tools are missing. Re-run `rustup-init.exe`, or install *Build Tools for Visual Studio* with the **Desktop development with C++** workload.
- **Windows SmartScreen warning on a downloaded `.exe`:** click **More info → Run anyway**. Builds made on your own PC aren't affected.
- **No icon on the `.exe`:** the build couldn't find the Windows resource compiler. The app works normally; installing the C++ Build Tools fixes the icon.

---

## Linux

Works on current desktop distributions with X11 or Wayland (Ubuntu, Debian, Fedora, Arch and others).

### 1. Install system packages and Rust (once)

**Ubuntu / Debian / Mint:**
```
sudo apt update
sudo apt install build-essential pkg-config libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev
```

**Fedora:**
```
sudo dnf install gcc pkg-config libxkbcommon-devel libxcb-devel openssl-devel
```

**Arch / Manjaro:**
```
sudo pacman -S --needed base-devel libxkbcommon libxcb openssl
```

Then install Rust:
```
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```
and open a new terminal.

### 2. Build and install

In the MaskLab folder:

```
./install/linux.sh
```

This installs, for your user only (no `sudo` needed):

- the program to `~/.local/bin/masklab`
- a menu entry, so MaskLab appears in your applications menu
- the icon

`./install/linux.sh local` builds only (`target/release/masklab`).

### Updating

Close MaskLab, run `git pull`, then `./install/linux.sh` again.

### Uninstalling

```
rm ~/.local/bin/masklab ~/.local/share/applications/masklab.desktop
rm ~/.local/share/icons/hicolor/*/apps/masklab.png
rm -r ~/.config/masklab        # settings and autosaves (optional)
```

### Troubleshooting

- **Open/Save dialogs don't appear:** MaskLab uses the desktop's standard file dialogs (*xdg-desktop-portal*). GNOME and KDE include them. On other desktops, install `xdg-desktop-portal` plus `xdg-desktop-portal-gtk` (or `-kde`).
- **`masklab: command not found` in a terminal:** `~/.local/bin` isn't on your PATH. The menu entry still works; to fix the terminal command, add `export PATH="$HOME/.local/bin:$PATH"` to `~/.bashrc`.
- **Window doesn't open on a remote / virtual machine:** MaskLab needs OpenGL. Install your distribution's Mesa packages (e.g. `mesa-utils`, `libgl1-mesa-dri`).

---

## Where MaskLab keeps its settings

Settings (grid, rulers, write fields, trace settings, recent files) and autosaves are stored outside the program, so updating or reinstalling never loses them:

| System | Folder |
|---|---|
| macOS | `~/Library/Application Support/MaskLab` |
| Windows | `%APPDATA%\MaskLab` |
| Linux | `~/.config/masklab` (or `$XDG_CONFIG_HOME/masklab`) |

Your designs and `.masklab` projects are ordinary files wherever you saved them.

---

## Ready-built downloads

To use MaskLab without installing Rust, download a ready-built program from the repository's **[Releases](https://github.com/UoM-EM/MaskLab/releases)** page:

| System | File | Install |
|---|---|---|
| macOS | [`MaskLab-macOS.zip`](https://github.com/UoM-EM/MaskLab/releases/latest/download/MaskLab-macOS.zip) | Unzip and drag **MaskLab.app** into Applications. The first time, right-click it → **Open**. If macOS says it's damaged or can't be verified, use **System Settings → Privacy & Security → Open Anyway**, or run `xattr -dr com.apple.quarantine /Applications/MaskLab.app`. This is because the download isn't notarised by Apple. |
| Windows | [`MaskLab-Windows.zip`](https://github.com/UoM-EM/MaskLab/releases/latest/download/MaskLab-Windows.zip) | Unzip and run **MaskLab.exe**. If SmartScreen warns, click **More info → Run anyway**. |
| Linux | [`MaskLab-Linux-x86_64.tar.gz`](https://github.com/UoM-EM/MaskLab/releases/latest/download/MaskLab-Linux-x86_64.tar.gz) | Extract and run `./MaskLab/masklab`. |

These are plain programs without Start Menu or applications-menu entries. For those, build with the scripts above.

Builds of the very latest code (between releases) are under the **Actions** tab → latest **Build** run → *Artifacts*.

### Making a release (maintainers)

1. Update the version in `Cargo.toml` and `CITATION.cff`, and add the changes to `CHANGELOG.md`. Commit and push.
2. Tag the version and push the tag:
   ```
   git tag -a v0.4.0 -m "MaskLab 0.4.0"
   git push origin v0.4.0
   ```
3. GitHub builds MaskLab on all three systems and publishes the release with the downloads (about 10–15 minutes). If Zenodo is connected, the release also gets a DOI.
