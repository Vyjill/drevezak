# Snapshots and the overlay

Two ways to see more than one design on the charts. For anyone weighing two drivers, two tunings or two box sizes.

## Snapshots

A snapshot keeps a design's curves on the charts, dashed, while you go on changing it. It lives in the **Comparison** group, at the bottom of the left panel.

| Control | Does |
|---|---|
| **Add snapshot** | Keeps the current design: enclosure type and values, driver, drive and losses. Named after its number, type and driver. |
| Checkbox | Shows or hides its curves |
| Name | Type over it to rename it; the charts' legends use it |
| **Restore** | Makes it the current design again, as one undo step |
| **✕** | Deletes it |

- **Up to five snapshots.** Each keeps its colour for its whole life: hiding or deleting another never repaints it.
- **Snapshots follow the frequency range.** Their curves are recomputed when you change it; everything else stays as it was taken.
- **Snapshots are saved in the project file**, with everything needed to recompute them, the driver included.
- **The Stack tab can place them**, as designs of their own. See [Designs](../stack/designs.md).

Snapshots show on every chart but the air velocity's. On the Max SPL chart, a snapshot draws the lower of its two limits.

## Overlay of 1, 2, 4 and 8 cabinets

**Overlay 1 / 2 / 4 / 8 cabinets on SPL**, in the **Drive** panel, draws the current design's SPL for those four cabinet counts on the SPL chart, in four shades of gray. It shows how much an array gains, and where: packed cabinets couple at low frequencies, where they gain 6 dB per doubling.

The overlay uses the current drive level for each cabinet. It is saved with the project.
