Kerfly 0.2.0: ready-made designs, a machine check, pieces you can rearrange, and many fixes. Kerfly is a friendly laser cutting and engraving app for GRBL lasers (GRBL 1.1, grblHAL, FluidNC, ESP32).

**Early version:** burning has only been tested against a simulated laser, not real hardware. Start on scrap, wear goggles, and check that Pause and Stop work on your machine.

| System | File |
| --- | --- |
| Windows 10/11 | `Kerfly-Windows.exe` |
| macOS, Apple silicon | `Kerfly-macOS-AppleSilicon.zip` |
| macOS, Intel | `Kerfly-macOS-Intel.zip` |
| Linux x86-64 | `Kerfly-Linux.tar.gz` |

The files are not signed. Windows: *More info → Run anyway*. macOS: *System Settings → Privacy & Security → Open Anyway*.

**New in this version**

- 19 ready-made designs to engrave and cut, with your own names and sizes
- Machine check: tries out every function of your laser, step by step
- Rearrange the pieces of a drawing, and pack them onto your sheets of material
- Sheet size: pieces are spread over as many sheets as needed

**Fixed: please update if you use 0.1.0**

- The laser dot could stay on although it was shown as off
- "Continue burn" was offered after reconnecting, when the position was no longer known
- A lost position or a wrong zero point is now noticed before outlines, test burns and moves, too
- The head stayed low after stopping a job that lowers it
- Pressing an end switch, or opening the lid outside a burn, no longer leaves the laser stuck
- Beam-width correction made holes larger when they were separate objects, and lost cuts between touching parts
- Joining objects could turn engraving into cuts
- On Linux, saving could overwrite another project with a similar name

**Everything else it does**

- Import SVG, DXF and pictures, or add text; engrave, draw lines or cut
- Line colours decide what is cut and what is only marked
- Cut and engrave settings are remembered for each material
- Adjust speed and power during a burn
- Copies in a grid
- Focus test, and a focus map that shows blurry spots across the whole bed
- Material test and sweep alignment for sharp, fast engravings
- Pause, stop, and continue an interrupted burn
