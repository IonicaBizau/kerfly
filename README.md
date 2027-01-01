# Kerfly

A friendly laser cutting and engraving app for Windows 10/11, macOS and Linux.

**Kerfly is free. If it is useful to you, please [donate with PayPal](https://paypal.me/ionicabizau).**

Works with lasers that run **GRBL** (GRBL 1.1, grblHAL, FluidNC, ESP32 boards), over USB or Wi-Fi. That covers most
hobby diode lasers. It does not support Ruida/DSP CO2 machines, galvo/fibre (EZCAD) lasers or Marlin.

Have a CNC router too? [Millfly](https://ionicabizau.github.io/millfly/) is Kerfly's sister app for GRBL routers ([source](https://github.com/IonicaBizau/millfly)).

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
Most of them have room for a name, also the ruler, bookmark, puzzle and bauble. For coasters and gift tags, type several names
with commas between them: each piece gets its own.

**Boards** has 250 more for cutting boards and the kitchen: ten layouts, such as a name below a picture, a stamp, a frame or
a recipe with lines to write on, each with 25 pictures. Type your own words, choose the width, or search for "coffee".

![Ready-made designs](docs/designs.png)

### Engraving designer

Press **Designer** to lay out an engraving on an area of an exact size. Start from one of 97 templates (occasions, quotes and
religious keepsakes) or from an empty one, then change every word and picture on the bed. The area can have an engraved
border, and an outline that is cut: square, rounded, oval or with an arched top.

![Engraving designer](docs/designer.png)

- **Text** has 18 built-in lettering fonts besides those on your computer, letter and line gaps, and a curve.
- **Line up and hold** puts things in line, shares out the gaps, and *holds* something in the middle or at a distance from an
  edge. It then stays there when you change the words, its size or the size of the artwork.
- **Guides and snapping**: edges, middles, equal gaps and your own guide lines attract what you move or resize. Hold Ctrl to
  move freely. Drag a guide off the bed to remove it.
- **Layers** lists everything on the bed. Locked things (key L) cannot be moved by accident.
- Drag the blue tab above the artwork to move everything on it. **Export SVG** saves it for other programs.

### Clipart

Press **Clipart** and pick a category on the left: religious, Christmas, Easter, Halloween, wedding, baby, celebrations,
animals, flowers, landscapes, kitchen, grill, hobbies, travel, home, corners, wreaths, frames and many more. Each one shows
everything Kerfly has for it, or only the kind you choose above:

- **Line drawings**: almost 900, drawn with thin lines.
- **Shaded**: about 550 grey pictures with soft gradients, like a carved relief. They are burnt like a photo.
- **Engravings** and **Icons and logos**: filled shapes, see below.

Search, choose a size, then click **Add to canvas** or drag the drawing onto the bed. It is an ordinary "Draw line" object.
When you resize it, Kerfly picks the shading that suits the new size. [How to add your own](clipart/README.md)

**Engravings** in the same window has 193 filled drawings, corners, frames and dividers of the engraving designer.

**Icons and logos** in the same window has the 2,163 icons of [Font Awesome Free](https://fontawesome.com), 572 of them logos.
They are filled shapes, so they are engraved; choose *Draw line* or *Cut* instead if you like. The icons are by Fonticons, Inc.
under [CC BY 4.0](clipart/ICONS-LICENSE.txt). Logos are trademarks of their owners.

### Rearrange the pieces

Press **Rearrange pieces** after importing, then drag each piece where you want it. Its holes and engraving come along,
unless you choose *Move engraving separately* (or hold Alt while dragging). Kerfly warns you when two pieces overlap.

**Arrange to save material** fits all pieces closely together by their real shape: into each other's corners, and small ones
into the holes of large ones (the small ones are then cut first). This takes up to ten seconds; **Stop** uses the best
arrangement found so far. Under *Turn pieces* you choose how freely they may turn; half turns keep the direction of the
wood grain. The gap is always kept.

Tick **Sheet size** and enter the size of your material to arrange the pieces on it. If they do not fit on one sheet,
Kerfly spreads them over several, and you burn one sheet at a time.

![Pieces packed closely](docs/pieces.png)

### Move the laser with a click

Press **Move to** on the left, then click on the bed: the laser head goes there with the laser off. The place under the
pointer is shown in millimetres, and nothing on the bed can be moved by accident meanwhile. Press Esc when you are done.
The arrows at the bottom right move the head from every view, in steps of 0.1 to 50 mm.
To type a place instead, use X and Y under **Move laser**.

Under **Move laser** you also choose the **origin**, the place that is X 0, Y 0: click a corner, an edge or the centre of the
bed in the small picture. The rulers and all coordinates then count from there, and nothing moves. The same small picture below
the size of a drawing chooses which point of it is measured, for example its centre.

### Burn at the laser head

Move the head to where your design should start on the material, then press **Origin at the laser** next to Start. That place
becomes X 0, Y 0, and the design moves there on the screen. Jobs always burn where they are drawn, so you see the exact place.
The small picture next to the button chooses which point of the design sits there: a corner, an edge or the middle. What you add
to an empty project goes to the origin, too. Press **Show outline** to check before you burn.

### Settings are remembered

Your last cut and engrave settings are kept for each material and laser strength, and are back the next time you start
Kerfly. *Back to suggested values* undoes your changes.

### Better results for each material

After a job Kerfly asks **How did it turn out?** Say *Perfect*, or pick what you see: almost through, burnt edges, too light,
visible lines, wrong size… Kerfly then proposes other settings, shows what changes and why, and keeps them for that
material once you agree. It remembers every try, so it narrows in on the right values. *Skip* costs one click, and the
question can be switched off.

You can do the same at any time with **How did it turn out?** under Material, for any material in the list.

### How long will it take?

At first the time is calculated from the speeds. Every finished burn teaches Kerfly how long your laser really takes, with
pauses left out. A design you burnt before shows its own measured time, and new designs profit from all burns so far.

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

## Donations

Kerfly is free. After a finished job it asks for a donation, and there is a **Donate** button at the top. It never asks while the
laser is busy. Once you open the donation page it stays quiet for 30 days. To switch it off for good, open *Settings → Support
Kerfly → Stop asking* and type the sentence shown there.

## Safety

Software cannot make a laser safe. Wear goggles for your laser's wavelength, ventilate, never leave a burning laser
alone, and know where its power switch is. Never laser PVC or vinyl.

## License

[MIT](LICENSE)
