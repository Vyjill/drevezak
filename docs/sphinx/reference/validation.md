# How the results are checked

For anyone deciding how far to trust drevezak's curves. Each check below runs on every change, unless the section says otherwise. What the model leaves out is on [The model](model.md#limits).

## The solver's physics

`cargo test` (crate `drevezak-core`) checks:
- **Special functions** (Bessel, Struve, Faddeeva) against 40-digit values.
- **Elements:** ducts and tapered segments are reciprocal, a segment splits into two halves, a sealed box and a duct match their closed forms, also at a half wavelength.
- **Rectangular openings** against an independent computation, which also gets their resistance from the power of the far field.
- **Coupling:** the power the openings put out equals the power through a far sphere; a room's field matches image sources within 0.05 dB; a mouth cut into two touching pieces keeps its impedance within 10⁻⁵, and so does a slot on the ground with its image against one slot of twice the height; the pair's reactance matches a direct integral within 10⁻⁵.

## The enclosure types

- **Against the prototypes.** The X1, mirrored double X1, MTB and F1 were first written as NumPy simulators. drevezak rebuilds each one and compares every chart curve, every volume, tuning and warning, to 1e-9. The prototypes count a vent's outer end twice and radiate slots as circles; the comparison patches both back.
- **The other types** have no prototype. Checks with known answers cover them: with no losses, a vented box's impedance minimum sits at its tuning and a rear-loaded horn's at its line's; chambers hold the air their outline draws; read-out lengths are the ducts'.
- **The language against the Rust types.** Each built-in type exists twice, as Rust code and as an enclosure-language file. For every preset, every built-in driver, and each parameter at its minimum and maximum, both must give the same network, section, read-outs, warnings and handles, and the same charts to 1e-9.

## The mathematics

The pages of [The mathematics](../math/index.md) redo every formula in NumPy and SciPy, independently of drevezak's code, and compare the results with the app's own numbers. Building this manual runs them; any disagreement fails the build.

## Against a published tapped horn

Checked once, on 2026-12-16; not repeated automatically.

The design: Marc.O's **MTH-4654**, a folded tapped horn for one RCF LF18G401 ([Hornplans](http://hornplans.free.fr/mth-4654.html), August 2010). Its plan states 103 dB at 1 W, 1 m in half-space, and F3 of 37 Hz for one cabinet, 33 Hz for four. The plan is "all rights reserved", so drevezak does not ship its dimensions.

How:
1. **The geometry** came from the plan's vector drawing, not read by eye.
2. **No built-in type has its layout**, so it was written as an [enclosure-language](../editor/language.md) type, which needed nothing new from the language.
3. **The comparison** used the response curves the plan publishes, digitised: one cabinet at 2.83 V and four at 1.41 V.

Result:

| | Plan | drevezak |
|---|---|---|
| F3, one cabinet | 37 Hz | 36.6 Hz |
| F3, four cabinets | 33 Hz | 32.8 Hz |
| Level, 40–120 Hz, one cabinet | | 0.4 dB above the plan on average, 0.6 dB spread |
| Level, 40–120 Hz, four cabinets | | 0.0 dB on average, 0.4 dB spread |
| Peaks above the band | 130 Hz, 200 Hz | same frequencies, within 0.5 dB |

- **Group delay** shows the same two peaks, but runs 5–9 ms higher in the passband, and the low peak is higher. drevezak's group delay runs from the drive to the mouth's flow; the plan does not state its reference.
- **The generic [Folded tapped horn](../enclosures/th.md)**, its dimensions fitted to the same curves, comes within 1.7 dB rms from 30 to 200 Hz. Its single fold cannot place the plan's 130 Hz peak.

## Packed cabinets

The Cabinet tab's **Cabinets** count and the Stack tab model packed cabinets in two different ways. Below 120 Hz they agree on what packing changes within 1.5 dB in free field, 2.7 dB on a rigid ground, whose images only the stack has: [Packed cabinets](../math/packing.md). They once disagreed by 12 dB for slot designs; that page tells why. In the stack, two packed one-driver X1s and one two-driver X1 agree within 0.3 dB.

## Not checked yet

- **Against measurements** of a built cabinet.
- **Against Hornresp** run on the same designs.
