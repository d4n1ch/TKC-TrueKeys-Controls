TKC TrueKeys Controls 0.3.8
Windows x64 / Larp and VODKA native mod

For VODKA, extract the ZIP beside vodka.exe and enable native mods in the
launcher. Press Home in game. Both hosts use the same mods\tkc-controls.dll.

At startup TKC sets vodka under [options] in truekeys.ini automatically.
The process vodka.exe (case insensitive) uses truekeys.ini beside the EXE
with vodka = on. Larp and other process names use bin\truekeys.ini with
vodka = off. Keep the original executable name. Existing bindings are retained.

Keep VODKA's bindings.ini separate. TrueKeys may disable VODKA keyboard
input via LARP_MNK_BINDINGS to avoid duplicate controls. Restart once if
prompted. Restore that keyboard setting when removing TKC.

Larp install or upgrade
1. Close Larp. Extract this ZIP into the folder that contains series-s.cmd
   and series-x.cmd. Replace mods\tkc-controls.dll and README-TKC.txt.
2. Start Larp with your usual launcher. Focus the game window and press Home.
   A previously configured menu key takes priority.
3. Debug logs are off by default. See Diagnostics below to enable them.

The DLL embeds the TrueKeys runtime and keycap library. Keep the original
launcher and Larp executable. An old bin\input_icons_truekeys.gfx
from TKC 0.2.x is unused by this version. Existing settings are preserved.
TKC creates these files only when missing.
    tkc.ini              Menu key and startup mode
    bin\truekeys.ini     Mouse settings, actions and context bindings

Using the menu
The mint border shows which pane has focus. The menu opens on the left.
The right pane shows the number of bindings in the selected category.
A scrollbar appears only when there are more than nine rows.

    Home                 Open or close
    Up / Down            Select a category on the left or a row on the right
    Right                Enter the settings pane
    Left                 Return to the categories while browsing settings
    Tab / Shift+Tab      Next / previous category while browsing
    Page Up / Page Down  Move nine rows in settings
    Enter                Edit the selected row or toggle the startup mode
    Esc                  Cancel an edit, go back or close from categories

Key Pressure
Progressive steering is on by default for cars, motorbikes and bicycles.
Steering starts at 10% and reaches 100% in 350 ms. Releasing returns to
center over 100 ms. Reversing starts a new turn immediately. For gentle
taps, increase Time to full turn. Turn Progressive steering off to restore
instant steering. Preview percentages show the input sent by TKC.
Press Enter to edit, Left / Right to adjust, Shift for five steps and
Enter to save or Esc to cancel. Close the menu to apply saved changes.
Trigger pressure key controls the separate meter. Tap Left Alt to toggle
or hold it and move the mouse up or down. Select the row to rebind it.

Reset to defaults
Select System, press Right, choose Reset to defaults and press Enter.
Cancel is selected first. Press Right then Enter to restore all bindings,
mouse settings and other truekeys.ini options. Esc cancels. Close the menu
and let active prompts clear to apply the reset. The menu key, startup
mode, debug setting and automatic host selection stay in place.

TKC saves the previous file as truekeys.ini.tkc-backup beside truekeys.ini.
Each reset that changes settings replaces that backup. To undo the reset,
close the game and copy the backup over truekeys.ini.

On a mouse slider, press Enter to start editing. The row turns gold.
Left / Right now adjust the value by 5 percentage points. Hold Shift to
adjust by 25. Press Enter to save or Esc to discard the preview. Closing
the menu or losing focus also discards an unconfirmed slider adjustment.

On a binding, press Enter, then press the new keyboard key or mouse button.
Use a key with a supported keycap. The menu key and Esc are reserved.
The menu is keyboard-operated. It does not pause the game. Use a safe spot.
Menu display
VODKA uses a Windows overlay above the game UI in windowed or borderless
mode. The menu follows the visible window size and closes on focus loss.
Larp keeps the game renderer with a desktop fallback. Existing INIs work.
To override, set menu_renderer in tkc.ini and restart.
    auto                 VODKA desktop overlay, Larp game renderer
    desktop              Windows overlay for windowed or borderless mode
    game                 In-game renderer for exclusive fullscreen
The game renderer may appear behind pause overlays. If a desktop overlay
is invisible in exclusive fullscreen, switch to borderless or try game.

Bindings save to disk immediately. Close the TKC menu to apply them.
If a game input popup is active, finish it with the previous key. TKC
waits until the editor is closed and detected input hints have been quiet
for 750 ms. It checks once a second. A persistent hint can delay the
change. The next launch always reads the saved file. Existing popup text
may keep the previous key until the game draws a new prompt.
Reopen the TKC menu after editing bin\truekeys.ini externally.
Native rows edit one action. A row such as VEHICLE / STEER LEFT moves the
entire context binding together. Some keys serve several different actions.
The current game control scheme supplies available action mappings. Select
Default, Classic or Left Handed in the game. TKC uses the same INI for all
schemes and skips actions the current scheme does not expose. Advanced
combinations, special layers and wheel targets can be edited in the INI.

Switching off
In System, set TrueKeys on next launch to Off, then restart Larp. Alternatively
set enabled = off in tkc.ini. Toggle defaults to toggle = Home. The menu is
still available when controls are off. When enabled, TKC requests stock
prompts with LARP_PROMPTS=xbox for the process so it can draw its own keycaps.
Keep host_pad = ignore for keyboard driving. This suppresses the host controller
feed once native bindings are active, including input from an actual controller.

Diagnostics
To enable logging, close Larp and add or change this line in tkc.ini
next to the series launchers.

    debug = on

Restart Larp to apply it. Set debug = off and restart to stop logging.
Missing or invalid values default to off, including on earlier installs.
Off leaves old logs untouched. On replaces logs\tkc.log at launch and
creates logs\truekeys-run<N>.log when TrueKeys controls start. The
numbered files can contain gameplay key presses. Larp manages play.log
independently.

Open logs\tkc.log for startup, hotkey, title matching, hook and menu events.
Look for 'Menu listener ready', 'Matched title', '587 title imports bound',
'Game UI callback received' and 'Native actions bound'. Press Home to record
a menu key event. Look for 'TKC menu renderer' and 'TKC desktop menu visible'.
For a binding change, look for 'TKC rebind', 'TKC reload deferred',
'TKC reload applied' and 'TKC prompt cache updated'. A 'TKC popup ERROR'
entry records a protected read failure. TKC leaves the original game result
alone in that case. Faults inside the game or other mods can still end
the process. Keep logs\play.log and logs\tkc.log before starting again.
Detailed controls logs are under logs\truekeys-run<N>.log and may include
gameplay key presses. Review logs before sharing them.
If no TKC log appears, check logs\play.log for tkc-controls and write errors.

Compatibility
Built for the stock Windows mod loader and the 1.0.2.1 title in LarpCity
1.3.1 NVIDIA. The DLL checks the loaded image, import bindings and hook
sites. Other title builds or mods that change the same sites may prevent
activation. An unsupported build can leave stock Xbox prompts while enabled.
Tests used a separate host and offline title data. Live gameplay, exclusive
fullscreen and every scheme or mission prompt have not been verified.

Uninstall
Close Larp and remove mods\tkc-controls.dll. The two INIs can be retained
for later use. Delete them only if they belong to TKC and you no longer need
the settings. No changes to Larp controls.ini are required.

Source and licensing
Based on FiveNine TrueKeys 0.4.4. TKC standalone changes are distributed under
GPL-3.0-only. Matching source, tests and build instructions accompany this
release in tkc-controls-0.3.8-source.zip. The notices and license follow.
