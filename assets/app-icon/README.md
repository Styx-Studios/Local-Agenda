# App icon

The icon is a calendar glyph (sky-blue body, light header band, white binder rings and "today" cell) on the suite night tile, hue 194.
The Android adaptive icon (`android/app/src/main/res/drawable/ic_launcher_*.xml`) redraws the same glyph as vectors.

## Files

| File | What it is |
|---|---|
| `localagenda.svg` | the master: the full-bleed 512 px tile (corner radius 100) Windows and Linux use as is |
| `localagenda-1024.png` | the SVG at 1024 px, for stores, README and the issue tracker |
| `hicolor/<size>x<size>/apps/com.localagenda.app.png` | the freedesktop icon theme tree (16 to 512 px) and the runtime window icon (256 px) |
| `hicolor/scalable/apps/com.localagenda.app.svg` | the scalable theme entry (a copy of the master) |
| `localagenda.ico` | the Windows icon: 16, 20, 24, 32, 40, 48, 64, 128 and 256 px, packed by `cargo xtask ico` |

Every one of them is generated from the SVG by `packaging/icons.sh`; the outputs are committed, so
building and packaging never need `resvg`.
