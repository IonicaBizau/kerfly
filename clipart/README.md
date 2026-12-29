# The clipart library

Kerfly ships with finished line drawings in `library.bin` and grey pictures with soft gradients in `shaded.bin`.
The app only reads these files; it never draws clipart itself. Both are made by `examples/make_clipart`:

    cargo run --release --example make_clipart            # writes library.bin and shaded.bin
    cargo run --release --example make_clipart -- DIR     # also writes every drawing to DIR as SVG, to look at

Every piece is stored for 50, 75 and 120 mm, because shading that is right at 120 mm would burn black at 50 mm.
The program prints a line starting with `CHECK` for every drawing with lines closer than 0.4 mm. There should be none.

## Add a plant

Copy a file in `recipes/`, change it, and run the program. The file name becomes the id. Each recipe gives nine pieces:
corner, border, divider, wreath, laurel, heart, frame, sprig and bouquet.

- `name`, `about`: what is shown, and more words to find it by
- `stem`: width of the main stem. `twigs`: side branches. `bunch`: stems in a bouquet
- `along`: what grows along the stems. The first one lies in front
- `tip`: what sits at the end of a stem; more than one take turns

Sizes are parts of the whole drawing: `0.15` is 15 mm at 100 mm. A part has:

- `part`: leaf, petal, round_leaf, heart_leaf, lobed_leaf, palm_leaf, spiny_leaf, frond, berry, acorn, flower, tulip, rose, bell,
  cluster, cone, pod, cotton, wheat_ear, bud_spike, needle_sprig
- `size`, `width` (compared to the length), `count` (petals, lobes, grains), `bend`, `stalk`
- `spacing`, `side` (alternate, both, outer, inner), `angle` in degrees, `from` and `to` (0 to 1 along the stem)
- `only`: the layouts it is used in

Other motifs, such as mandalas and animals, are functions in `examples/make_clipart/figures.rs`.
Kitchen motifs, name frames and emblems are in `kitchen.rs`.
Religious motifs, holidays and other occasions are in `occasions.rs`. `shade.rs` turns drawings into the grey pictures.
The categories are shown in the groups listed in `GROUPS` in `src/ui/clips.rs`.
`designer.json` and `designer.tsv` hold the templates and drawings of the engraving designer, and `assets/fonts` its lettering.
`node scripts/import_designer.mjs PAGE.html` makes them from the Engraving Designer page.
`icons.tsv` holds the icons of Font Awesome Free. `python scripts/make_icons.py PACKAGE` makes it from their npm package.

Look at the SVG files before you keep a new piece. Crowded ones go into `LEFT_OUT` in `main.rs`.
