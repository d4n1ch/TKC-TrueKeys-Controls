# TKC — TrueKeys Controls for Larp/VODKA

**Windows x64 · GPL-3.0-only**

TrueKeys Controls (TKC) for Larp and VODKA. A standalone keyboard and mouse controls mod featuring in-game key remapping, accurate keyboard prompts, adjustable mouse sensitivity, progressive keyboard steering and trigger pressure controls. Powered by TrueKeys.

Press <kbd>Home</kbd> to browse key bindings, remap an action or adjust mouse sensitivity. Supported game prompts show the keys you’ve assigned.

![Land Vehicles with Horn on G, forks on Num 8 and Num 5, and the settings pane selected](docs/images/bindings.png)

## Automatic host detection

Both hosts use the same `mods/tkc-controls.dll`.

At startup TKC sets vodka under [options] in truekeys.ini automatically.
The process vodka.exe (case insensitive) uses truekeys.ini beside the EXE
with vodka = on. Larp and other process names use bin\truekeys.ini with
vodka = off. Keep the original executable name. Existing bindings are retained.

Keep VODKA's bindings.ini separate. TrueKeys may disable VODKA keyboard
input via LARP_MNK_BINDINGS to avoid duplicate controls. Restart once if
prompted. Restore that keyboard setting when removing TKC.

## Menu display

VODKA now draws the TKC menu in a separate Windows overlay so the pause sidebar cannot cover it. Use **borderless or windowed mode**. TKC centers the panel in the game window even when the internal render resolution is lower. The panel closes if the game loses focus.

Larp keeps its in-game menu. Existing settings work without edits. To override the automatic choice, set `menu_renderer = desktop` or `menu_renderer = game` in `tkc.ini` and restart. For exclusive fullscreen, try `game` if the desktop menu is invisible. The game renderer can appear behind pause overlays. Set `menu_renderer = auto` to restore host detection.

## Install or update

1. Close the game and download the Windows ZIP ending in `-dropin-windows.zip` from the [latest release](https://github.com/d4n1ch/TKC-TrueKeys-Controls/releases/latest).
2. Extract the ZIP into the folder for your host. Replace the previous TKC files if prompted.
   - **Larp** — Use the folder containing `series-s.cmd` and `series-x.cmd`.
   - **VODKA** — Use the folder containing `vodka.exe` and enable native mods in the launcher.
3. Launch the game as usual. Focus the game window and press <kbd>Home</kbd> or your custom menu key.

The archive contains just two files. The DLL includes the TrueKeys runtime and keycap library. Your launchers and existing settings stay in place.

```text
Game folder/
├── mods/
│   └── tkc-controls.dll
└── README-TKC.txt
```

**Compatibility** · The reference build is LarpCity 1.3.1 NVIDIA with title 1.0.2.1 and the stock Windows mod loader. TKC checks the title at startup. Other builds, exclusive fullscreen and individual mission prompts still need testing.

## Find a binding

The menu opens on the left. A mint border marks the active pane. Choose a category to see its binding count, then move right to browse the list. A scrollbar appears when more than nine rows are available.

For example, open **Land Vehicles** to find **Horn** on <kbd>G</kbd>. Forklift controls have their own rows for <kbd>Num 8</kbd> and <kbd>Num 5</kbd>, so <kbd>W</kbd> and <kbd>S</kbd> stay available for driving.

| Browse aircraft controls | Scroll through vehicle bindings |
| --- | --- |
| ![Aircraft category with 31 bindings and separate pitch and roll keys](docs/images/aircraft.png) | ![Vehicle list at row 34 of 66 with the scrollbar halfway down](docs/images/scrolling.png) |

| Key | Action |
| --- | --- |
| **Home** | Open or close TKC |
| **↑ / ↓** | Select a category or row |
| **→ / ←** | Enter settings or return to categories |
| **Tab / Shift + Tab** | Next or previous category |
| **Page Up / Page Down** | Move nine rows |
| **Enter** | Edit a binding, adjust a slider or change a system option |
| **Esc** | Cancel, go back or close the menu |

The menu leaves gameplay running. Choose a quiet spot before editing.

### Change a key

Select a binding, press **Enter**, then press the new key or mouse button. TKC saves it immediately. Close the menu to let the change apply. If a prompt is already open, finish it with the previous key. TKC waits for active input hints to clear before reloading. Existing prompts may keep their old label until the game redraws them.

> [!WARNING]
> Live rebinding of native actions is experimental. A crash was reported when changing Phone to ↑ with a popup open. TKC defers reloads and guards popup reads. The original crash still needs in-game verification. For the safest way to edit `[native]` bindings, close the game first and edit `bin/truekeys.ini` for Larp or `truekeys.ini` for VODKA.

### Adjust mouse sensitivity

Choose **Mouse** and select Look, Aim, Vehicle, Vertical or Radial Wheel. Press **Enter** to turn the row gold. Use **← / →** to adjust by 5 percentage points, or hold **Shift** for steps of 25. **Enter** saves and **Esc** discards the preview.

![Mouse settings with Look selected for editing at 105 percent](docs/images/sensitivity.png)

*These images are rendered offline from TKC’s menu drawing commands using default bindings. The slider preview shows an example adjustment.*

### Key Pressure

Open **Key Pressure** to soften steering taps in cars, on motorbikes and on bicycles. The feature follows your steering bindings. Walking, boats, aircraft and minigames keep their original response.

![Key Pressure with time to full turn selected and steering input previews](docs/images/pressure.png)

**Progressive steering** defaults to **On**, including upgrades. A quick 50 ms tap sends about 18% input. Hold for 350 ms to reach 100%. The preview shows the input TKC sends. Vehicle handling can change how far the wheels actually turn. Switch the feature **Off** for instant steering.

| Setting | Default | Effect |
| --- | --- | --- |
| Initial strength | 10% | Input on first press |
| Time to full turn | 350 ms | Increase for gentler taps |
| Return to center | 100 ms | Set to 0 for an immediate stop on release |
| Maximum strength | 100% | Input cap while holding |
| Steering curve | Progressive | Choose Linear for a constant rate of increase |
| Trigger pressure key | Left Alt | Tap to toggle the separate pressure meter or hold to adjust it with the mouse |

Press **Enter** to edit a slider, use **← / →** to adjust, then press **Enter** to save or **Esc** to cancel. **Shift** moves five steps. Changing direction starts a fresh turn immediately. Holding both directions centers steering. Close the menu and let active prompts clear to apply changes.

### Reset to defaults

Choose **System → Reset to defaults** and press **Enter**. The first choice is **Cancel**. Press **→** to select **Reset**, then **Enter** to confirm. **Esc** cancels.

This restores all bindings, mouse settings and other options in `truekeys.ini`. The menu key, startup mode, logging and automatic host detection stay in place. Close the menu and let active prompts clear for the changes to apply.

![System reset confirmation with Cancel selected](docs/images/reset.png)

TKC keeps one backup alongside the active INI. Each reset that changes settings replaces `truekeys.ini.tkc-backup`. To undo the last reset, close the game and copy that backup over `truekeys.ini`.

## Settings and removal

TKC creates missing configuration files on first launch.

| File | Purpose |
| --- | --- |
| `tkc.ini` | Menu key, renderer, startup mode and debug logging |
| `bin/truekeys.ini` (Larp) or `truekeys.ini` (VODKA) | Bindings, mouse settings and trigger pressure |
| `logs/tkc.log` | Startup, menu, reload and popup diagnostics |

Choose **Default**, **Classic** or **Left Handed** in the game. TKC shares one configuration across schemes. Available actions depend on the selected scheme.

- **Disable** — Set **System → TrueKeys on next launch** to **Off** and restart the game. The TKC menu remains available.
- **Uninstall** — Close the game and remove `mods/tkc-controls.dll`. Keep both INI files to retain your settings.

## Debug logging

Logging is **off by default**, including upgrades with no `debug` entry. To troubleshoot, close the game and set this line in `tkc.ini` in the game folder.

```ini
debug = on
```

Restart the game. TKC replaces `logs/tkc.log` on startup and creates a numbered `logs/truekeys-run<N>.log` when the controls start. These files can contain gameplay key presses. Set `debug = off` and restart to stop logging. Existing logs stay on disk. Larp controls its own `play.log` independently.

## Troubleshooting

If **Home** does nothing, check `toggle` in `tkc.ini` and, with debugging enabled, look for `Menu listener ready` in `logs/tkc.log`. If that file is missing, search `logs/play.log` for `tkc-controls`. Check the `TKC menu renderer` log entry to see which renderer was selected.

For a bug report, include your host (Larp or VODKA), its version, the TKC version, control scheme, action, assigned key and what the prompt displayed. Save the logs before restarting. Review them before sharing, especially `truekeys-run*.log`, which can include gameplay key presses.

## Credits and license

**[FiveNine](https://github.com/FiveNine) created [TrueKeys](https://github.com/FiveNine/truekeys).** TKC is an independent fork based on [TrueKeys v0.4.4](https://github.com/FiveNine/truekeys/tree/v0.4.4). The original project provides native keyboard and mouse input, context bindings, keyboard prompts and trigger pressure.

TKC adds mod loading for Larp and VODKA, the two-pane controls editor, sensitivity sliders, prompt fixes and reload diagnostics. Thanks to Kenney for the input artwork and the DejaVu project for the font outlines.

[Build instructions](BUILD-TKC.md) · [GPL-3.0-only license](LICENSE) · [Third-party notices](THIRD-PARTY.md)

