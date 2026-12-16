# The model

What drevezak simulates, how, and where it stops being right. For anyone deciding how far to trust a curve, or comparing with another simulator. The formulas, and every step from a design to its charts, are in [The mathematics](../math/index.md).

## In one paragraph

A cabinet is an acoustic network: nodes hold pressures, elements carry air flows between them. Chambers are lumped volumes; ducts and tapered segments are exact tubes, so their pipe resonances show; openings radiate as flanged pistons into half-space, circles or rectangles; drivers follow the Thiele-Small model. The network is solved exactly at each frequency, small-signal and linear, in about a millisecond for 500 frequencies.

## The network

Every element carries one flow (m³/s, rms). The acoustic diagram draws them.

| Element | Model |
|---|---|
| Chamber | A lumped compliance, V / (ρc²): one pressure throughout, no standing waves inside |
| Branch | Resistance, mass and compliance in series: a leak, a vent loss, a passive radiator's membrane |
| Duct | An exact lossless tube (a transmission line), its length and area as given |
| Par segment | An exact tube whose area changes linearly along its length (a 2D wedge), solved with Bessel functions |
| Radiator | One or more flanged pistons of the opening's area, radiating into half-space: circles, or rectangles for slots and mouths |
| Driver | Thiele-Small, with Le as a plain inductor; several in parallel are one element |

Air: density ρ = 1.205 kg/m³, speed of sound c = 343 m/s.

**Exact tubes, not lumped masses.** A duct is solved as a tube, not as a mass of air. A port therefore shows its pipe resonances, and a long line its quarter-wave ones; a tube that is a half-wavelength long, where a lumped model fails, is handled too.

## Drivers

drevezak turns the datasheet's Fs, Qes, Qms, Vas, Sd and Re into the driver's moving mass, compliance, force factor and mechanical resistance, so the simulated driver reproduces those values exactly. Le is a plain inductor.

- **Excursion** is the cone's peak travel: √2 × the rms.
- **The thermal limit** is the SPL at the rated power Pe, taken as √(Pe · Re) volts on one driver.
- **The Xmax limit** is the SPL at which the cone first reaches Xmax.

## Radiation

- **Every opening is a flanged piston** of its area, radiating into half-space: as if mounted in an infinite wall, here the ground. Its radiation mass is the opening's outer end correction.
- **Its shape:** round ports and cones are circles. Slots, and mouths that span the cabinet's width, are rectangles: a long slot's end correction is much smaller than a circle's of the same area.
- **SPL is at 1 m in half-space**, all openings summed as if they sat at one point, with their phases. Power is each opening's radiated power, as the SPL it would give at 1 m.

## End corrections

A port's air moves as if the port were longer than it is: each end adds a correction.

- **The duct gets the inner end only**: 0.614 · a, a being the opening's radius (an unflanged end); for a slot, the radius of a circle of its area.
- **The radiator is the outer end.** A flanged piston's radiation mass is already the outer correction: (8 / 3π) · a for a circle, less for a rectangle ([its formula](../math/cabinet.md#slots-and-mouths-rectangles)).
- **Tunings and port lengths** use L plus both corrections, so the length the read-outs give is the length to cut.

Adding a flanged correction to the duct while also radiating from a piston would count the outer end twice: the simulated tuning would then sit below the one computed for the port.

## Losses

Both follow Small's definitions, at fB, the tuning of the vented chamber concerned:

| Loss | Element | Value |
|---|---|---|
| Leakage, Ql | A resistance from each vented chamber to the outside | R = Ql / (2π fB · C), C = V / (ρc²) |
| Vent loss, Qp | A resistance in series before each vent's duct | R = 2π fB · M / Qp, M = ρ · L_eff / S, L_eff with both end corrections |

- Defaults: Ql = 7, Qp = 100. Both can be turned off. See [Drive, range and losses](../cabinet/drive.md#losses).
- **Sealed chambers** get no leakage: they are airtight by design.
- **Chambers built of tapered segments** (the centre and cone chambers of the mirrored double X1, the MTB and the F1) get none either.
- **Folded rear-loaded horn**: leakage on the rear chamber and a loss at the line's throat, both at the chamber's resonance with the line, M being the mass of the whole line.
- **Folded tapped horn**: none; it has no chamber and no vent.
- **Split-path paraflex**: leakage on the cone chamber and a loss at the long path's start, at the chamber's resonance with that path; a loss at the bay's start, at the short path's quarter wave.

## Arrays of cabinets

The **Cabinets** count builds one network for the whole array, as if the cabinets were packed together:
- chamber volumes, duct areas and driver counts × n;
- radiators × n, each its own opening;
- **joined openings** (full-width slots and mouths) become one opening of n times the area, since packed cabinets merge them: a rectangle n times as long. Its outer end correction grows a little with it, so its tuning drops a little: tunings in the read-outs are the array's.

The Stack tab models the same array cabinet by cabinet. Below 120 Hz the two agree on what packing changes within about 2.5 dB: [Packed cabinets](../math/packing.md).

SPL, power, excursion and air velocity are then the array's; impedance is one cabinet's, as its amplifier channel sees it.

## Drive

**Volts** are at each cabinet's terminals. **Watts into Re** become V = √(P · Re / n), n drivers per cabinet in parallel.

## Floors

When a volume, area or length closes up to nothing, the solver floors it (0.1 L, 0.1 cm², 0.1 mm) so that the network still solves, and a warning says why. The curves of such a design mean little.

## The stack's sound field

In the Stack tab:
- **Each opening is a monopole**, a point source of its flow, at its place in its cabinet: p = jωρ · U · e^(−jkr) / (4πr).
- **Rigid ground**: each source adds its mirror image under the ground. A cabinet on the ground then gives, at 1 m, the half-space pressure the Cabinet tab charts.
- **The cabinets are solved together.** Each design's network is reduced to its radiators, exactly (it is linear). The pressure in front of each opening, from every opening, its image and in a room the walls, then loads it; all the flows solve one system per frequency. An opening's own load: a monopole's resistance, so that the power put out is the power carried away, and the reactance of the flanged pistons it stands for, circles or rectangles as in the Cabinet tab, so that tunings stay as it reads them.
- **Openings of one face** (packed cabinets' faces count as one) add the air mass between them: their mutual reactance is that of two rectangular pistons in one flange. A mouth cut into touching pieces then keeps the whole mouth's tuning. A face standing on a rigid ground makes one flange with its image: a slot at its foot and its image act as one slot of twice the height. A face lying on the ground has it for flange: its images add no air mass.
- **Filters** scale each cabinet's drive. They are analog prototypes, which a 48 kHz DSP matches at bass frequencies.
- **Mics** leave out the time of flight from the nearest sounding opening in their phase and group delay.
- **Disable coupling** (debug options) solves each design alone, as one cabinet at its drive level, under the Cabinet tab's half-space loads; filters then multiply its flows.

Not modelled: the cabinets' faces as baffles for the sound sent out (an opening's resistance is a point source's at any height), directivity, the cabinets' shadow and diffraction, air absorption, soft grounds (grass, loose earth) whose reflection depends on frequency and angle.

## Rooms

A room is a closed box with rigid walls, made lossy:
- **The field is a sum of the room's modes**, each excited by every source and heard at every point.
- **Absorption**: each surface's coefficient α becomes a small wall admittance, α / 8, which damps every mode (Morse's first-order perturbation). Oblique modes then decay as Sabine's formula says. Valid while α stays below about 0.3; α does not depend on frequency.
- **Convergence near sources**: each mode is weighted so that every source becomes a small Gaussian blob, then that weighting is divided back out. On the maps, the result is exact from about 0.75 m off a source.
- Checked against image sources, within 0.05 dB.
- **Reverberation time** is Sabine's; the **Schroeder frequency** 2000 · √(T / V).

- **Between openings**, for coupling: the room's field less the open air's over its floor, split as Ewald sums are. The modes give every image of a source as a Gaussian of width 1 m at most; the rest of each image's field, which vanishes a few widths away, comes from its closed form for the images that near.

The cabinets neither shadow nor scatter.

## Limits

drevezak is meant for the bass, where cabinets are small against the wavelength. What it leaves out matters more as frequency rises:
- **Standing waves inside chambers**: chambers are lumped. Above the frequency whose half-wavelength fits the box's longest inside dimension, the real cabinet has resonances the model has not.
- **Cone breakup** and the cone's own directivity.
- **The voice coil's lossy inductance**: a plain Le makes the top end fall too fast.
- **Interference between openings** in the Cabinet tab, which sums them at one point; the Stack tab places them.
- **Baffle diffraction**: the Cabinet tab radiates into half-space, as if the cabinet were on the ground against an infinite wall.

And at any frequency:
- **Small signal, linear**: no port compression, no suspension or motor non-linearity, no power compression. Max SPL is the linear limit.
- **Lossless tubes**: no friction along ducts, no stuffing or absorption inside, no cabinet-wall vibration.
