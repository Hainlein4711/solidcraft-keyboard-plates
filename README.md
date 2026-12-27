# Keyboard Plates for SolidCraft

![Keyboard Plates overview](images/workshop-card.png)

Type your keyboard layout as one line of key widths and get a finished switch plate for [SolidCraft](https://solidcraft.io/): square cut-outs at the right pitch, stabilizer cut-outs under the long keys, rounded corners and mounting holes, ready to 3D print, laser-cut or CNC-mill. A macro pad with its plate and a tray case, and a small switch tester to try switches, take two clicks. MX-style and Choc-style (low profile) switches are supported. Everything is exact native geometry, built by a clean-room Rust/WebAssembly plugin.

**Requires SolidCraft 0.68.0 or newer.** If the install fails, update SolidCraft first.

## Install

1. **SolidCraft Workshop:** Open [Keyboard Plates on SolidCraft Workshop](https://workshop.solidcraft.io/plugin/hainlein/keyboard-plates) and click **Open in SolidCraft**.
2. **Or Install from URL:** In SolidCraft choose **Preferences › Plugins › Install from URL…** and enter:
   ```text
   Hainlein4711/solidcraft-keyboard-plates
   ```

The plugin requests no folder access, no command groups, and no network permissions.

## Tools

All three tools are in the **Keyboard Plates** drop-down. Each builds new bodies beside what is already in the design; nothing existing is changed.

| Tool | In the Keyboard Plates drop-down | Description |
|---|---|---|
| `keyboard-plates.switch-plate` | **Keyboard Switch Plate** | A switch plate from a layout text, up to 150 keys: plain or notched cut-outs, plate-mount stabilizer cut-outs for keys of 2u and wider, margin, corner radius and 4, 6 or 8 mounting holes. The reply gives the key count, the plate size and every stabilizer's position. |
| `keyboard-plates.macro-pad` | **Macro Pad (Plate + Case)** | A 3×3, 4×4, 4×5, 5×5 or 2×4 macro pad without typing a layout: the plate and a tray case with walls, floor, screw standoffs under the plate's holes and a USB-C opening in the back wall. |
| `keyboard-plates.switch-tester` | **Switch Tester** | A small plate with 1 to 8 switch cut-outs in a row on two feet, to try switches or to find the right cut-out fit for your printer. |

### Writing a layout

Rows are separated by `|` or new lines, keys by commas. Each number is a key's width in units (1u = one key pitch):

| You type | You get |
|---|---|
| `1,1,1,1\|1.5,1,1,1.5` | Two rows: four 1u keys, then 1.5u, two 1u and 1.5u. |
| `1,-0.5,1` | A half-unit gap between two keys (a negative number is a gap). |
| `0.25: 1.75,1,1` | The row shifted a quarter unit to the right before its first key. |

Keys are 1u to 10u wide and one unit tall; a row is at most 40 units wide; at most 20 rows and 150 keys. Row 1 is the top row. A text that does not follow these rules is refused with a message that names the row and the item.

A 60% layout, for example:

```text
1,1,1,1,1,1,1,1,1,1,1,1,1,2
1.5,1,1,1,1,1,1,1,1,1,1,1,1,1.5
1.75,1,1,1,1,1,1,1,1,1,1,1,2.25
2.25,1,1,1,1,1,1,1,1,1,1,2.75
1.25,1.25,1.25,6.25,1.25,1.25,1.25,1.25
```

### Switches and cut-outs

| Switch type | Cut-out | Key pitch | Plate (default) |
|---|---|---|---|
| MX-style | 14.0 mm square | 19.05 mm | 1.5 mm |
| Choc-style (low profile) | 13.8 mm square | 18 mm across, 17 mm down | 1.2 mm |

- **Cut-out style:** `Plain square`, or (MX-style only) `Notched`, which adds a 0.8 mm deep, 3.1 mm tall notch near each corner of the left and right sides so a switch can be opened while it sits in the plate.
- **Cut-out fit adjustment (mm):** added to every cut-out's width and height (−0.3 to +0.5 mm). Printed holes usually come out a little small; print the switch tester first and try +0.1 or +0.2 mm.
- **Stabilizers:** keys of 2u to 2.75u get two housing cut-outs 23.876 mm apart, 3u keys 38.1 mm, 6.25u keys 100 mm and 7u keys 114.3 mm. The slots for the housings, the notches and the channel that joins them for the wire follow the metal frame cut-out in Cherry's MX Series datasheet. On keys of 3u and longer the height of the wire channel (4.6 mm) is an estimate from the drawing, which gives no size for it. Other widths of 2u and more, and every Choc-style key (their stabilizers mount on the PCB), get none; the reply's `notes` say which keys. Test-fit one stabilizer before cutting a plate from metal.
- **Plate thickness (mm, 0 = switch default):** switches clip into the plate only at about 1.5 mm (MX-style) or 1.2–1.3 mm (Choc-style). A thicker plate is built, and the reply notes that the switches will rest in it without clipping.

The reply of **Keyboard Switch Plate** has `key_count`, `rows`, `width_u`, `plate_size_mm`, `stabilizer_count` and `stabilizers` (for each stabilized key: its number, row, width, centre in mm from the plate's lower-left corner and the housing spacing).

### Macro pad

The plate sits inside the case walls with 0.5 mm of clearance on each side and rests on four standoffs; four screws hold it (M2: 2.4 mm holes in the plate and 1.7 mm pilot holes in the standoffs, M3: 3.4 mm and 2.5 mm). **Room under the plate (mm)** is the space for switch pins, wiring and a controller board: at least 8.5 mm for MX-style and 5.5 mm for Choc-style switches, and 8.5 mm with the USB-C opening (13 × 7 mm, a slot for a common cable plug, in the back wall at the left, centre or right). **Arrangement** places the plate beside the case, ready to print, or inside it to see the finished pad.

### Switch tester

The plate floats on two 8 mm feet; **Stand height (mm, 0 = auto)** is the height of the plate's top (14 mm for MX-style, 10 mm for Choc-style), and must leave the switch pins clear of the table.

## In SolidCraft

![Keyboard Plates in SolidCraft](images/in-app.png)

## Previews

| 60% plate with stabilizers (`switch-plate`) | Staggered rows with a 6.25u space bar, notched cut-outs (`switch-plate`) |
|---|---|
| ![60% switch plate](images/switch-plate-60-percent.png) | ![Two staggered rows with a 6.25u space bar](images/switch-plate-space-row.png) |

| 4×4 macro pad, plate and case (`macro-pad`) | Choc-style 2×4 macro pad, assembled (`macro-pad`) | Switch tester (`switch-tester`) |
|---|---|---|
| ![4x4 macro pad](images/macro-pad.png) | ![Assembled 2x4 macro pad](images/macro-pad-assembled.png) | ![Switch tester](images/switch-tester.png) |

## Build & Test

```sh
./build.sh
```

`build.sh` runs the unit tests, builds the WebAssembly component, checks the package and runs every case in `keyboard-plates/tests` with `solidcraft-cli plugin test --require-cases`.

## Works well with

- **[Enclosures](https://workshop.solidcraft.io/plugin/hainlein/enclosures)** — Build custom split-box or hinged travel cases around your keyboard or macro pad.
- **[FDM Mounts & Hardware](https://workshop.solidcraft.io/plugin/hainlein/fdm-mounts)** — Add USB-C panel cutouts and PCB snap clips for controller boards.
- **[FDM Toolkit](https://workshop.solidcraft.io/plugin/hainlein/fdm-toolkit)** — Calibrate switch cutout fit with tolerance tests and add heat-set inserts for case screws.
- **[KLE Keyboard Plate Importer](https://workshop.solidcraft.io/plugin/hainlein/kle-import)** — Start from a Keyboard Layout Editor file instead of a layout line.

## More plugins by hainlein

All free and open source:

- **Electronics:** [Enclosures](https://workshop.solidcraft.io/plugin/hainlein/enclosures), [Reference Parts](https://workshop.solidcraft.io/plugin/hainlein/reference-parts), [KiCad PCB Importer](https://workshop.solidcraft.io/plugin/hainlein/kicad-import), [OLED Mockup](https://workshop.solidcraft.io/plugin/hainlein/oled-mockup), [Rack Maker](https://workshop.solidcraft.io/plugin/hainlein/rack-maker), [Smart Home Mounts](https://workshop.solidcraft.io/plugin/hainlein/smarthome-mounts), [Fan & Airflow](https://github.com/Hainlein4711/solidcraft-fan-airflow)
- **Workshop:** [Brackets](https://workshop.solidcraft.io/plugin/hainlein/brackets), [Extrusion Kit](https://workshop.solidcraft.io/plugin/hainlein/extrusion-kit), [Wall Mounts](https://workshop.solidcraft.io/plugin/hainlein/wall-mounts), [Tool Inserts](https://workshop.solidcraft.io/plugin/hainlein/tool-inserts), [Workshop Jigs](https://workshop.solidcraft.io/plugin/hainlein/workshop-jigs), [Joinery](https://workshop.solidcraft.io/plugin/hainlein/joinery), [Vac Adapter](https://workshop.solidcraft.io/plugin/hainlein/vac-adapter), [Cable Chain](https://workshop.solidcraft.io/plugin/hainlein/cable-chain)
- **3D printing:** [FDM Toolkit](https://workshop.solidcraft.io/plugin/hainlein/fdm-toolkit), [FDM Mounts & Hardware](https://workshop.solidcraft.io/plugin/hainlein/fdm-mounts), [Project Bundle Exporter](https://workshop.solidcraft.io/plugin/hainlein/project-bundle-export), [OpenSCAD Subset Importer](https://workshop.solidcraft.io/plugin/hainlein/openscad-import), [ArcWeave](https://workshop.solidcraft.io/plugin/hainlein/arcweave), [ArcWeave Exporter](https://workshop.solidcraft.io/plugin/hainlein/arcweave-export)
- **Hobby:** [Board Game Inserts](https://workshop.solidcraft.io/plugin/hainlein/boardgame-inserts), [KLE Keyboard Plate Importer](https://workshop.solidcraft.io/plugin/hainlein/kle-import), [Camera Rig](https://workshop.solidcraft.io/plugin/hainlein/camera-rig), [Astro Mounts](https://workshop.solidcraft.io/plugin/hainlein/astro-mounts), [FPV Parts](https://workshop.solidcraft.io/plugin/hainlein/fpv-parts), [Model Rocketry](https://workshop.solidcraft.io/plugin/hainlein/rocketry), [Sim Rig](https://workshop.solidcraft.io/plugin/hainlein/sim-rig), [Bike & Vanlife](https://workshop.solidcraft.io/plugin/hainlein/bike-vanlife), [Hydro & Aqua](https://workshop.solidcraft.io/plugin/hainlein/hydro-aqua)

## Feedback

Found a bug, or missing a switch type or stabilizer size? Leave a comment on the [SolidCraft Workshop page](https://workshop.solidcraft.io/plugin/hainlein/keyboard-plates) or open an issue on [GitHub Issues](https://github.com/Hainlein4711/solidcraft-keyboard-plates/issues). Every comment is read and answered.

## Support

[![Ko-fi](https://img.shields.io/badge/Ko--fi-support-FF5E5B.svg?logo=ko-fi&logoColor=white)](https://ko-fi.com/hainlein) [![Buy Me a Coffee](https://img.shields.io/badge/Buy%20Me%20a%20Coffee-support-FFDD00.svg?logo=buy-me-a-coffee&logoColor=black)](https://www.buymeacoffee.com/spookyger0)

Keyboard Plates is free and open-source (`MIT OR Apache-2.0`). If it saves you time or helps with your projects, you can optionally support its development on [Ko-fi](https://ko-fi.com/hainlein) or [Buy Me a Coffee](https://www.buymeacoffee.com/spookyger0).

## Licence

Dual-licensed under **MIT OR Apache-2.0** (`LICENSE-MIT`, `LICENSE-APACHE`). `solidcraft-workshop.json` lists `Apache-2.0`. Independent clean-room plugin, not affiliated with SolidCraft or any switch maker; switch names describe compatible switch families only.
