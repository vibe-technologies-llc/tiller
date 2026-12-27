# Installing the desktop app

Each release includes an installer for Windows, a disk image for macOS and packages for Debian,
Ubuntu, Fedora and Arch Linux.

Neither the Windows installer nor the macOS app is signed with a paid certificate. Both systems
therefore warn you the first time you run them. Check the file's SHA-256 against the release before
going on.

## Check the file first

Every release includes a `SHA256SUMS` file and lists each file's SHA-256 digest on the release page.

On Windows, in PowerShell:

```powershell
Get-FileHash tiller-<version>-x86_64-setup.exe -Algorithm SHA256
```

On macOS, in Terminal:

```sh
shasum -a 256 tiller-<version>-macos.dmg
```

The digest must match the line for that file in `SHA256SUMS` before you open it.

## Windows

Download `tiller-<version>-x86_64-setup.exe` and run it.

- **SmartScreen warning:** Windows shows *Windows protected your PC* because the installer is not
  signed. Select **More info**, then **Run anyway**.
- **No administrator rights needed:** tiller installs for your user only, into
  `%LOCALAPPDATA%\Programs\tiller`, and adds an entry to the Start menu.
- **Upgrading:** run the newer installer over the existing copy. If tiller is running, Setup tells
  you to close it (or offers to close it for you) before updating.
- **Uninstalling:** remove tiller from **Settings → Apps → Installed apps**. Your saved printers and
  settings in `%APPDATA%\tiller` are left alone.
- **From a terminal:** starting tiller from the Start menu opens no console window. Running
  `tiller --help`, `tiller --version` or `tiller mcp` from PowerShell, Command Prompt or an AI
  assistant still writes to that terminal or pipe.

## macOS

Download `tiller-<version>-macos.dmg` (for macOS 12 and newer, on both Apple silicon and Intel Macs),
open it and drag **tiller** into **Applications**.

- **Gatekeeper warning:** macOS refuses to open an unsigned app the first time, saying it cannot
  verify the developer. Try to open **tiller** once, then open **System Settings → Privacy &
  Security**, scroll to **Security** and press **Open Anyway**. You can also clear the download flag
  in Terminal after copying it into Applications:

  ```sh
  xattr -dr com.apple.quarantine /Applications/tiller.app
  ```

- **Local network:** macOS asks whether tiller may find devices on your local network so it can
  connect to your printers and list ones that announce themselves.
- **Upgrading:** drag the newer **tiller** into **Applications** and choose **Replace**.
- **Uninstalling:** move **tiller** from **Applications** to the Bin. Your saved printers and
  settings in `~/Library/Application Support/tiller` are left alone.

## Linux

Debian, Ubuntu, Fedora and Arch packages (`tiller` for the desktop app and `tiller-server` for
`tillerd`) are on the same release.

On Wayland tiller draws its own title bar, edges and shadow. Start it with `tiller --system-decorations`
to leave them to the desktop.

On Arch Linux the desktop app alone can be built and installed from a copy of this repository:

```sh
cd packaging/arch/desktop
makepkg -si
```

`git pull` and the same command bring it up to date, and `sudo pacman -R tiller` removes it. Your saved printers and
settings in `~/.config/tiller` are left alone.
