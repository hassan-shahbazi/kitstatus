# kitstatus

kitstatus is a status bar in Kitty panels, for Sway on Linux and for macOS. The bar opens one panel per display. It is made of modules, and each module is a small program of its own.

```
 +--------------------------------------------------------------------------+
 | 1 2 3                  Sat 2026-12-26 - 13:45          CPU 1% | MEM 11%  |
 +--------------------------------------------------------------------------+
   left: sway             center: clock                   right: cpu, memory
```

## How it works

- The script `kitstatus` opens a `kitten panel` on every display. All panels share one Kitty process, separate from your terminals.
- The program `bar` runs in each panel. It starts the modules, draws their blocks and sends them their clicks.
- A module prints its blocks as JSON lines in the [i3bar protocol](https://i3wm.org/docs/i3bar-protocol.html). A program that speaks this protocol works as a module, whatever its language.
- A module that ends is started again after 5 seconds. Its error output is discarded.
- The bar ends when the displays change, and the service opens it again on the current ones.

## Requirements

- Kitty 0.51 or newer, tested on 0.51.1.
- Sway on Linux. The bar finds the displays with `swaymsg`, so other compositors do not work.
- A Nerd Font for the icons. The default is `DejaVuSansM Nerd Font`, set in `kitty/panel.conf`.
- The tools of the modules you list, see the table under Modules.

## Install on NixOS or nix-darwin

The flake has a Home Manager module. Add the input to your flake:

```nix
inputs.kitstatus.url = "github:hassan-shahbazi/kitstatus";
```

Import the module in your Home Manager configuration and enable it. `inputs` must reach that configuration, for example through `home-manager.extraSpecialArgs = { inherit inputs; };`.

```nix
{ inputs, pkgs, ... }:
{
  imports = [ inputs.kitstatus.homeManagerModules.default ];

  programs.kitstatus = {
    enable = true;
    left = [ [ "sway" ] ];
    center = [ [ "clock" "%a %Y-%m-%d - %H:%M" ] ];
    right = [
      [ "docker" ]
      [ "cpu" ]
      [ "memory" ]
      [ "disk" "/" ]
      [ "keyboard" "English (US)=en" "Finnish=fi" ]
      [ "volume" "${pkgs.pulseaudio}/bin/pactl" ]
      [ "command" "60" "uname -r" ]
    ];
  };
}
```

After a rebuild the bar runs as the user service `kitstatus`, with systemd on Linux and launchd on macOS. On Linux it starts with `graphical-session.target`, which `wayland.windowManager.sway.systemd.enable` provides.

| Option | Default | Meaning |
|---|---|---|
| `enable` | `false` | Run the bar |
| `left`, `center`, `right` | see `config.json` | Modules, left to right, each a list of a command and its arguments |
| `settings` | `{ }` | Values that replace `resourcesFont`, `height` and `colors` of `config.json` |
| `extraConfig` | `""` | Lines added to the bar's Kitty config, such as `font_family` |
| `package` | this flake's package | The kitstatus package |

The default of `left` is empty on macOS. The bar uses the `dark-theme.auto.conf`, `light-theme.auto.conf` and `no-preference-theme.auto.conf` files that Home Manager puts in `~/.config/kitty`, for example through `programs.kitty.autoThemeFiles`.

## Install without Nix

```sh
make install
```

`make install` needs cargo. It installs the script into `~/.local/bin`, the bar and its modules into `~/.local/libexec/kitstatus`, and a config into `~/.config/kitstatus`. An existing config is kept. `make uninstall` removes everything except the config.

On Linux it also installs a systemd user service. Sway must pass its environment to systemd and start the service, so add this to the Sway config:

```
exec systemctl --user import-environment WAYLAND_DISPLAY SWAYSOCK && systemctl --user start kitstatus
```

On macOS, remove `sway` from `config.json` and run `~/.local/bin/kitstatus` from a launchd agent with `KeepAlive`. Set `KITTEN` to the path of `kitten` when it is not on the agent's `PATH`.

To give the bar the colours of your terminals, link Kitty's theme files beside the config:

```sh
ln -s ~/.config/kitty/*-theme.auto.conf ~/.config/kitstatus/
```

## Configure

`kitstatus [DIR]` reads `DIR/config.json` and `DIR/panel.conf`. `DIR` is `~/.config/kitstatus` by default.

| Key in `config.json` | Meaning |
|---|---|
| `left`, `center`, `right` | Modules, left to right, each a list of a command and its arguments |
| `resourcesFont` | Font size in pt |
| `height` | Bar height in px; one row needs `ceil(resourcesFont * 1.25) + 3` |
| `colors.resources` | Text colour of a block without its own |
| `colors.warning`, `colors.critical` | `fg` and `bg` of those levels |

A colour is a palette index from 0 to 255, which follows the Kitty theme, or `"#rrggbb"`, or `null` for Kitty's foreground. A command without a slash is a module of kitstatus. Any other program needs its full path.

`panel.conf` is the Kitty config of the bar. Kitty does not watch it, so restart the service after an edit. `pkill -USR1 kitty` also reloads it, together with your terminals.

## Modules

| Module | Platform | Shows | Click |
|---|---|---|---|
| `agents KITTEN` | both | Working and blocked [kitcrew](https://github.com/hassan-shahbazi/kitcrew) masters | Focus the main Kitty |
| `battery` | both | Battery percent and charging | |
| `calendar` | macOS | Events left today | Open the next event |
| `calendar COMMAND [CLICK]` | Linux | Timed events left today from an iCal address, `?` until the first read | Open the next event's link, else run the shell command CLICK |
| `check SECONDS ICON COMMAND` | both | ICON in green while the shell command COMMAND succeeds, in red while it fails | |
| `clock FORMAT` | both | Time in a strftime format | Open Calendar on macOS |
| `command SECONDS SHOW [CLICK]` | both | First line that the shell command SHOW prints | Run the shell command CLICK |
| `cpu` | both | CPU use | |
| `disk PATH` | both | Used share of a volume, and of the metadata on btrfs | |
| `display-lock` | macOS | Whether the display may sleep | Keep it awake or let it sleep |
| `docker` | both | Number of running containers | Open Docker Desktop on macOS |
| `gpu` | macOS | GPU use | |
| `gpu INDEX LABEL` | Linux | Use and memory of an NVIDIA GPU, needs `nvidia-smi` | |
| `keyboard` | macOS | Keyboard language | Next layout |
| `keyboard NAME=TEXT...` | Linux | TEXT for the active Sway layout NAME | Next layout |
| `mail` | macOS | Unread mails | Open Mail |
| `mail URL USER COMMAND [CLICK]` | Linux | Unread mails of an IMAP inbox, `?` while it cannot be read | Run the shell command CLICK |
| `memory` | both | Memory in use | |
| `pull-requests GH` | both | Your failed and ready pull requests on GitHub | Open the inbox |
| `remote-control COMMAND` | both | State that `COMMAND status` prints: on, connecting, failed or off | Run `COMMAND toggle` |
| `scratchpad [CLICK]` | Linux | Number of windows in the Sway scratchpad | Run the shell command CLICK |
| `slack` | macOS | Slack's badge | Open Slack |
| `spaceman` | macOS | Spaceman workspaces of the display | |
| `sway` | Linux | Sway workspaces of the display, and the binding mode | Switch to the workspace |
| `volume` | macOS | Volume in six steps or muted, and the battery level of a headset | Mute or unmute |
| `volume PACTL` | Linux | Volume in six steps or muted, needs `pactl` | Mute or unmute |
| `vpn NAME` | macOS | Whether the VPN service NAME is connected | Connect or disconnect |
| `vpn nordlayer` | Linux | Whether NordLayer is connected, and its gateway | |
| `vpn mullvad` | Linux | Whether Mullvad is connected, and the place of its relay | Connect or disconnect |
| `vpn tailscale` | Linux | Whether Tailscale is connected, and its exit node | Connect or disconnect |

`GH`, `KITTEN` and `PACTL` are the paths of those programs. On Linux `docker` reads the rootless socket `$XDG_RUNTIME_DIR/docker.sock`.

### Credentials of `mail` and `calendar`

`COMMAND` is the path of an executable, without arguments, that prints the secret: the IMAP password for `mail`, the iCal address for `calendar`. A calendar address works like a password, since anyone who has it can read the calendar. The module runs it on every read and stores nothing, so kitstatus does not know where the secret lives: a keyring, `pass`, a file. `config.json` can be world-readable, so the secret itself does not belong there. A secret goes to curl and the helper through stdin and never into their arguments. An empty output means no secret, and the module shows `?`.

```json
["mail", "imaps://imap.gmail.com", "me@example.com", "/home/me/.local/bin/mail-password", "foot -e aerc"]
["calendar", "/home/me/.local/bin/calendar-address", "xdg-open https://calendar.google.com"]
```

`mail` reads the count with `curl` every 60 s. When the server refuses the login (curl exit code 67), it waits 30 minutes, because repeated wrong logins can lock the account. A Gmail account needs an app password.

`calendar` runs the helper `calendar-events` from the directory of its own program. It needs Python with `recurring-ical-events`, which handles repeats, exceptions and time zones, and reads the calendar every 10 minutes. An address such as `https://me%40example.com:password@example.com/calendar.ics` logs in with that user and password, both percent-encoded. A refused login waits 30 minutes, as in `mail`. A link opens only when it is a single `https://` token from the event's `X-GOOGLE-CONFERENCE` or `URL`.

### Examples for `command`

A dark mode switch:

```json
["command", "5",
 "dconf read /org/gnome/desktop/interface/color-scheme | grep -q dark && echo dark || echo light",
 "dconf read /org/gnome/desktop/interface/color-scheme | grep -q dark && s=light || s=dark; dconf write /org/gnome/desktop/interface/color-scheme \"'prefer-$s'\""]
```

A button that lists dunst's notifications in rofi, newest first:

```json
["command", "3600", "echo history",
 "dunstctl history | jq --raw-output0 '.data[0] | sort_by(-.timestamp.data)[].message.data' | rofi -dmenu -markup-rows -sep '\\0' -eh 4"]
```

## Write a module

1. Copy `modules/clock` to `modules/NAME` and set the name in its `Cargo.toml`.
2. Implement `Module` from `module/src/lib.rs`, which also documents the protocol.
3. For a module of one platform, add its name to the lists in `flake.nix` and `Makefile`.
4. Run it with `cargo run -p NAME -- ARGS`. It prints a line per change.

`KITSTATUS_OUTPUT` holds the name of the display that the module runs on.

## Test

`make test` runs the unit tests of the modules that build on your platform. `nix develop` gives a shell with cargo and shellcheck.
