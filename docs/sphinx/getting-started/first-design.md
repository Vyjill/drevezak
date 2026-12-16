# Your first design

A ten-minute walk through a vented subwoofer: choose the type and the driver, tune it, push it to full power, compare two sizes and save. For anyone new to drevezak; no acoustics knowledge needed beyond "a port extends the bass".

## 1. Choose a vented box

A new project opens on a sealed box with the first built-in driver.

1. In the **Enclosure** panel, top left, choose **Vented (bass reflex)**.
2. Look at the left panel: **General** (the type and its description, the **Driver**, the **Drive**), then **Parameters** (**Box**, **Ports**, **Proportions**, **Construction**, then **Losses**), then **Comparison**.

The defaults are a 150 L box tuned to 32 Hz with two 120 mm ports. The read-outs under the views give the box's size, its net volume and tuning, and the port length the tuning needs (351 mm here).

## 2. Read the response

The eight charts at the bottom all share the frequency axis. Start with the first one, **SPL at 1 m**:

- **combined** is what you hear: cone and ports together.
- **cone** and **port** are each opening alone. Around the tuning, the port takes over from the cone.

Hover any chart: the crosshair follows on every chart, and each legend shows its values at that frequency. See [Charts](../cabinet/charts.md) for what each chart means.

## 3. Change the tuning

1. In **Ports**, drag **Tuning** down to 28 Hz, or type `28` in its box.
2. Watch the read-outs: the port grows to 485 mm.
3. A warning appears under the read-outs: *Port longer than its chamber is deep: it needs a bend*.

Warnings never stop the simulation; they tell you the cabinet cannot be built as drawn. Set the tuning back to 32 Hz with {kbd}`Ctrl+Z` (undo).

You can also drag the red dot at the inner end of the port in the section: it sets the port's length, and so the tuning, while the box keeps its outer size.

## 4. Drive it hard

At the default 2.83 V the cabinet is barely working. Give it its full rated power:

1. In **Drive**, set the unit next to **Level** to **W into Re**, and the level to `900` (the driver's rated power).
2. **Cone excursion**: below the tuning the curve shoots far above the red **Xmax** line. The cone is unloaded there: a high-pass filter in front of the amplifier would protect it.
3. **Air velocity in the vents**: the curve crosses the 17 m/s line around the tuning. Ports that fast chuff and compress. Raise **Port diameter** or **Ports** until it stays under the line, and watch the port length grow with the area.
4. **Max SPL**: the lower of its two curves, excursion or thermal, is what the cabinet can really play.

## 5. Compare two sizes

1. In **Comparison**, press **Add snapshot**. The current curves stay on the charts, dashed.
2. Set **Net volume** to 200 L.
3. The bigger box goes deeper: compare the solid and dashed SPL curves below 50 Hz.

Rename a snapshot by typing over its name; **Restore** makes it the current design again. See [Snapshots and the overlay](../cabinet/compare.md).

## 6. Save

Press **Save** ({kbd}`Ctrl+S`). The project file keeps everything: the enclosure type and its values, the driver's own values, the drive, the losses and the snapshots. It opens the same on any machine. See [Files and libraries](../reference/files.md).

## Where next

- Shape the cabinet by its handles, and see what is simulated: [Section, read-outs and warnings](../cabinet/enclosure.md), [Section, diagram and 3D](../cabinet/views.md).
- Try another driver, or enter your own: [Drivers](../cabinet/driver.md).
- Put several cabinets together and map their sound field: [The Stack tab](../stack/index.md).
