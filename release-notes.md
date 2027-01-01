Kerfly 0.3.1: clipart, an engraving designer, tighter nesting, a free choice of origin, and advice for better results. Kerfly is a friendly laser cutting and engraving app for GRBL lasers (GRBL 1.1, grblHAL, FluidNC, ESP32).

**Early version:** burning has mostly been tested against a simulated laser, and nesting and the corner fix only there. Start on scrap, wear goggles, and check that Pause and Stop work on your machine.

| System | File |
| --- | --- |
| Windows 10/11 | `Kerfly-Windows.exe` |
| macOS, Apple silicon | `Kerfly-macOS-AppleSilicon.zip` |
| macOS, Intel | `Kerfly-macOS-Intel.zip` |
| Linux x86-64 | `Kerfly-Linux.tar.gz` |

The files are not signed. Windows: *More info → Run anyway*. macOS: *System Settings → Privacy & Security → Open Anyway*.

**New in 0.3**

- Asks for a [donation](https://paypal.me/ionicabizau) after a finished job; can be switched off under Settings
- Clipart: almost 900 line drawings and about 550 shaded pictures, sorted by category
- 250 board designs for cutting boards and the kitchen
- Engraving designer with 97 templates, guides, snapping and layers
- Icons and logos of Font Awesome Free
- Arrange to save material now fits pieces together by their real shape, small ones into the holes of large ones
- Move the laser with a click on the bed, or by typing coordinates; the arrows are always on screen
- Choose the origin: a corner, an edge or the centre of the bed
- **Origin at the laser**: the design goes to where the head is, and jobs always burn where they are drawn. This replaces *Burn position*
- The ruler counts from left to right with the numbers at the top, and its length can be chosen
- Put a name on the ruler, bookmark, coasters, puzzle, bauble and other ready-made designs; several names with commas give every tag or coaster its own
- Asks how a job turned out, and suggests better settings for that material
- Time estimates learn from your finished burns
- Resizing keeps the proportions, if you like

**Fixed**

- Corners of cut shapes could stay attached where the cut starts and ends

**Everything else it does**

- Import SVG, DXF and pictures, or add text; engrave, draw lines or cut
- Line colours decide what is cut and what is only marked
- Cut and engrave settings are remembered for each material
- Adjust speed and power during a burn
- Copies in a grid
- Machine check that tries out every function of your laser, step by step
- Rearrange the pieces of a drawing on as many sheets as needed
- Focus test, and a focus map that shows blurry spots across the whole bed
- Material test and sweep alignment for sharp, fast engravings
- Pause, stop, and continue an interrupted burn
