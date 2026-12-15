# TKC 0.3.8 for Windows x64

The standalone entry point lives in crates/runtime/src/tkc_standalone.rs.
The Cargo workspace retains the upstream TrueKeys version 0.4.4.
Use PowerShell 7 from this folder, Rust 1.98.1 with the x64 MSVC target
and the Visual Studio C++ build tools. All assets needed at build time
are included. The build does not use a game installation.

Run `./build-tkc.ps1` to compile the release DLL, run the tests and
create target/tkc-controls-0.3.8-dropin-windows.zip. The script extracts
the actual ZIP into ten disposable directories under target and tests
each copy of the DLL in a separate process. The test host loads only the
mod and an optional synthetic data-only PE. The latter delays the final
import and has no matching UI call. The expected outcome is that TKC
waits until binding completes and refuses the invalid UI site.

For offline validation, run `python check_image.py <cached-title-dll>`.
The script reads a local file as data. It does not execute title code.
Use `./preview.ps1 -Page 4` after the tests to rasterize the vehicle
panel from the same shapes sent to the in-game renderer. Pages 0 and 6
show mouse and aircraft. Use `-Mode Settings` or `-Mode Edit` on pages 0
and 4 to see the right pane focused or editing. Page 4 also accepts
`-Mode Middle` and `-Mode Bottom` to inspect scrollbar positions.
Use `./preview.ps1 -Page 12 -Mode Settings` for Key Pressure and page 13
in Edit mode for the reset confirmation.
The steering tests exercise remapped turns, reversal, frame timing, release,
context changes and an upgrade from a configuration without steering values.
The previews are generated offline from the menu drawing commands.
The editor tests check reset cancellation, external edits, backup failure,
the saved backup, both host defaults and repeated resets.

The x64 MSVC build compiles crates/runtime/src/tkc_popup.c with cl.exe.
It finds the tools with vswhere.exe, or TKC_CL can point to the full
Hostx64\x64\cl.exe path. The import library for the SEH handler is generated
from the Windows ntdll export. No new runtime files are distributed.
The guard handles access violations and in-page errors during short field
and token copies. It never unwinds through Rust or catches game callbacks.
The editor tests use a synthetic input prompt and a temporary INI to
check Phone to Up, deferred activation and exception logging.

The raw mod uses a single startup thread to initialize the logger, resolve
Windows services and set the INI paths. A second worker matches modules
and checks imports. The game UI callback starts TrueKeys. Only the game
thread touches the movie renderer. The separate menu worker reads the
configured hotkey only when a window of this process has focus.

The VODKA menu uses a non-activating Windows layered popup. The Win32
test uses an offscreen client to check placement, no activation, topmost
ordering, resizing and hide/reopen. The editor session test checks that
VODKA defers reloads without publishing a duplicate GFx menu. For a live
check, open the ESC sidebar in VODKA at a reduced render scale, press
Home, then resize and switch applications to check alignment and focus.

The official LarpCity 1.3.1 NVIDIA title image and ABI were the reference.
The checks cannot prove compatibility with future title or launcher changes.
The remaining manual checks are opening the menu in the game, testing
input suppression, changing sensitivity, confirming prompts in each scheme
and checking mission-specific actions. No game assets or Larp binaries
are in the source package.
