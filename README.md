# Kerfly

A friendly laser cutting and engraving app for Windows 10/11, macOS and Linux.

Works with lasers that run **GRBL** (GRBL 1.1, grblHAL, FluidNC, ESP32 boards), over USB or Wi-Fi. That covers most
hobby diode lasers. It does not support Ruida/DSP CO2 machines, galvo/fibre (EZCAD) lasers or Marlin.

![Designing a badge](docs/design.png)

> **Early version.** Burning has only been tested against the built-in simulated laser, not real hardware yet. Try it on
> scrap first, check that Pause and Stop work on your machine, and please report what you find.

## Download

Get the latest version from the [releases page](https://github.com/IonicaBizau/kerfly/releases).

- **Windows 10/11:** run `Kerfly-Windows.exe`; nothing to install. It is not signed, so Windows may warn: *More info → Run anyway*.
- **macOS 11 or newer:** unzip and open Kerfly. It is not notarised, so the first time allow it in *System Settings → Privacy & Security → Open Anyway*.
- **Linux (x86-64):** unpack and run `./kerfly`. For USB access your user usually has to be in the `dialout` (Arch: `uucp`) group.

## First burn

1. Start Kerfly, pick your laser's wattage, press **Connect my laser**. Work area, speed limits and power scale are read from the machine.
2. Drop in a picture or drawing (SVG, DXF, PNG, JPG, WebP, TIFF, BMP, GIF) or add text.
3. Choose your material. Speeds and powers are filled in as a starting point.
4. **Show outline** draws the job's border with a dim dot so you can place the material. Then **Start**.

No laser at hand? *Connect laser → More ways to connect → Use the practice laser* simulates one.

### Colours decide what happens

| In an SVG or DXF | Kerfly |
| --- | --- |
| Filled shapes (SVG) | engraves them |
| Red lines | cuts them |
| Blue, cyan or green lines | draws them lightly |
| Black and other lines | cuts them; if the file also has red lines, draws them lightly |

Every line colour can be changed with one click after importing. Boxes.py files are recognised and use their own colours.
Try it with [the piggy bank](piggy-bank-sheet-1-of-1-laser.svg) for 3 mm plywood:

![Piggy bank sheet](docs/piggy-bank.png)

### Ready-made designs

Press **Designs** to start from one of 19 samples: keyrings, signs, coasters, gift tags, ornaments, a jigsaw puzzle, a box
with finger joints, a mandala and more. Names, sizes and the thickness of your material can be changed first.

![Ready-made designs](docs/designs.png)

### Rearrange the pieces

Press **Rearrange pieces** after importing, then drag each piece where you want it. Its holes and engraving come along,
unless you choose *Move engraving separately* (or hold Alt while dragging). **Arrange to save material** packs all pieces
closely together, and Kerfly warns you when two of them overlap.

Tick **Sheet size** and enter the size of your material to arrange the pieces on it. If they do not fit on one sheet,
Kerfly spreads them over several, and you burn one sheet at a time.

![Pieces packed closely](docs/pieces.png)

### Settings are remembered

Your last cut and engrave settings are kept for each material and laser strength, and are back the next time you start
Kerfly. *Back to suggested values* undoes your changes.

## Focus & tests

| Tool | What it does |
| --- | --- |
| Check the machine | Goes through ten functions with you: connection, switches, homing, directions, pause and stop, fast moves, dot, air, power and exact size. Says what helps when something is wrong, and gives you a report to copy. |
| Find the focus | Burns a line at several heights, or one line along a tilted board. Pick the thinnest spot, get the exact height. Fully automatic with a motorised Z axis. |
| Check the whole bed | Burns small marks across the area (3×3 to 9×9), then shows a heat map of blurry spots. Judge by eye, or load a phone photo and let Kerfly measure it. With three heights it reports how many mm each spot is off, and which side to lower or shim. |
| Material test | A grid of speeds and powers. Click the best square to use or save it. |
| Sharpen engravings | Measures and corrects the offset between left and right sweeps. |

![Machine check](docs/machine-check.png)

Where is the bed out of focus? The map shows it (sample data):

![Focus map](docs/focus-map.png)

| Focus test | Material test |
| --- | --- |
| ![Focus test](docs/focus.png) | ![Material test](docs/material.png) |

## More screenshots

| Live progress | Preview |
| --- | --- |
| ![Burning](docs/burning.png) | ![Preview](docs/preview.png) |
| **Photos** | **Dark mode** |
| ![Photo settings](docs/photo.png) | ![Dark mode](docs/dark.png) |

## Why engravings are quick and clean

- Blank areas are skipped, and separate items are engraved separately when that is faster.
- The sweep direction (sideways or front-to-back) is chosen by estimated time.
- Run-up distance is calculated from the machine's real acceleration instead of a fixed percentage.
- Photo rows never ask for more commands than the USB link can carry. Such rows are slowed smoothly and power is reduced to match.
- Dots are trimmed for the beam's width so dark areas keep their detail.
- **Burn faster, same darkness** raises speed and power together where the machine has room for it.

## Reliability

- The laser is driven by its own thread. Imports, toolpaths and previews run on others.
- If a graphics driver fails at startup, Kerfly tries another: DirectX 12/Metal/Vulkan, then OpenGL, then processor-only drawing.
- Unsaved work is kept every 20 seconds and offered again after a crash or power cut.
- Interrupted burns can be continued from where they stopped, as long as the material has not moved. If the laser may have lost its position, Kerfly says so instead of guessing.
- Speed and power can be adjusted while burning; the space bar pauses.
- The computer is kept awake during a burn.

Settings, `crash.log` and the recovery file are in `%APPDATA%\Kerfly`, `~/Library/Application Support/Kerfly` or `~/.config/Kerfly`.

## Building

    cargo run --release          # run
    scripts/test.sh              # all tests, in parallel
    packaging/macos.sh           # dist/Kerfly.app

`.github/workflows/build.yml` builds the program for all three systems on every push.

## Safety

Software cannot make a laser safe. Wear goggles for your laser's wavelength, ventilate, never leave a burning laser
alone, and know where its power switch is. Never laser PVC or vinyl.

## License

[MIT](LICENSE)
