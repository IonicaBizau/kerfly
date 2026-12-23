First public version of Kerfly, a friendly laser cutting and engraving app for GRBL lasers (GRBL 1.1, grblHAL, FluidNC, ESP32).

**Early version:** burning has only been tested against a simulated laser, not real hardware. Start on scrap, wear goggles, and check that Pause and Stop work on your machine.

| System | File |
| --- | --- |
| Windows 10/11 | `Kerfly-Windows.exe` |
| macOS, Apple silicon | `Kerfly-macOS-AppleSilicon.zip` |
| macOS, Intel | `Kerfly-macOS-Intel.zip` |
| Linux x86-64 | `Kerfly-Linux.tar.gz` |

The files are not signed. Windows: *More info → Run anyway*. macOS: *System Settings → Privacy & Security → Open Anyway*.

- Import SVG, DXF and pictures, or add text; engrave, draw lines or cut
- Line colours decide what is cut and what is only marked
- Cut and engrave settings are remembered for each material
- Adjust speed and power during a burn
- Copies in a grid
- Focus test, and a focus map that shows blurry spots across the whole bed
- Material test and sweep alignment for sharp, fast engravings
- Pause, stop, and continue an interrupted burn
