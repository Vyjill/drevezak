//! Physics checks: special functions against 40-digit mpmath values, element identities,
//! and networks against their closed-form solutions.

use drevezak_core::acoustics::{self, Air};
use drevezak_core::charts::{gradient, unwrap};
use drevezak_core::special::{piston_resistance, struve_h1};
use drevezak_core::{Complex64 as C64, Driver, Element, Error, GROUND, Network, ThieleSmall};

const STRUVE_H1: [(f64, f64); 15] = [
    (0.001, 2.1220657664208815e-07),
    (0.05, 0.0005304280638755775),
    (0.5, 0.05217374424234107),
    (1.0, 0.1984573362019444),
    (2.5, 0.8631542066565353),
    (5.0, 0.8078119457940645),
    (8.0, 0.4881160461214211),
    (12.0, 0.5838573246424439),
    (16.0, 0.8170541118759702),
    (18.0, 0.6467223523183012),
    (19.0, 0.4888090512655272),
    (22.0, 0.7613330422262764),
    (30.0, 0.72175037834699),
    (80.0, 0.7061151114728683),
    (300.0, 0.669872393806172),
];

const PISTON_R: [(f64, f64); 7] = [
    (0.001, 1.2499999479166677e-07),
    (0.1, 0.001249479275160049),
    (1.0, 0.11989882851013296),
    (1.99, 0.41974925221425974),
    (2.01, 0.4268058796470101),
    (6.0, 1.0922279527091885),
    (40.0, 0.9936980840981208),
];

fn rel(a: f64, b: f64) -> f64 {
    ((a - b) / b).abs()
}

fn crel(a: C64, b: C64) -> f64 {
    (a - b).norm() / b.norm()
}

fn lf18g401() -> Driver {
    ThieleSmall {
        fs: 33.0,
        re: 4.8,
        le: 1.8e-3,
        qes: 0.30,
        qms: 7.6,
        vas: 0.268,
        sd: 0.122,
        xmax: 9e-3,
        p_rated: 900.0,
    }
    .to_driver(&Air::default())
}

#[test]
fn struve_h1_matches_mpmath() {
    for (x, want) in STRUVE_H1 {
        let tol = if x < 10.0 { 2e-13 } else { 5e-9 };
        assert!(rel(struve_h1(x), want) < tol, "H1({x}): {} vs {want}", struve_h1(x));
    }
}

#[test]
fn piston_resistance_matches_mpmath() {
    for (x, want) in PISTON_R {
        assert!(rel(piston_resistance(x), want) < 1e-14, "R({x}): {} vs {want}", piston_resistance(x));
    }
}

#[test]
fn ducts_and_par_segments_are_reciprocal() {
    let air = Air::default();
    for f in [10.0, 171.5, 500.0, 2000.0] {
        assert!((acoustics::duct(&air, 0.05, 1.0, f).det() - 1.0).norm() < 1e-12);
        assert!((acoustics::par(&air, 0.02, 0.3, 0.8, f).det() - 1.0).norm() < 1e-9);
        assert!((acoustics::par(&air, 0.3, 0.02, 0.8, f).det() - 1.0).norm() < 1e-9);
    }
}

#[test]
fn par_segment_splits_into_two_halves() {
    let air = Air::default();
    let (s1, s2, l) = (0.02, 0.3, 0.8);
    for f in [15.0, 120.0, 480.0] {
        let whole = acoustics::par(&air, s1, s2, l, f);
        let (h1, h2) = (
            acoustics::par(&air, s1, (s1 + s2) / 2.0, l / 2.0, f),
            acoustics::par(&air, (s1 + s2) / 2.0, s2, l / 2.0, f),
        );
        let cascade = [
            h1.a * h2.a + h1.b * h2.c,
            h1.a * h2.b + h1.b * h2.d,
            h1.c * h2.a + h1.d * h2.c,
            h1.c * h2.b + h1.d * h2.d,
        ];
        for (got, want) in cascade.into_iter().zip([whole.a, whole.b, whole.c, whole.d]) {
            assert!((got - want).norm() <= 1e-9 * want.norm().max(1e-6), "{f} Hz: {got} vs {want}");
        }
    }
}

#[test]
fn par_with_equal_areas_is_a_duct() {
    let air = Air::default();
    let (p, d) = (acoustics::par(&air, 0.1, 0.1 * (1.0 + 5e-5), 0.5, 80.0), acoustics::duct(&air, 0.1, 0.5, 80.0));
    assert_eq!(p, d);
}

#[test]
fn sealed_box_matches_closed_form() {
    let (air, d, eg) = (Air::default(), lf18g401(), 2.83);
    let mut net = Network::new(air);
    let (front, rear) = (net.node(), net.node());
    let drv = net.add(Element::Driver { front, rear, driver: d, count: 1 }).unwrap();
    let rad = net.add(Element::Radiator { node: front, area: d.sd, count: 1, name: "cone".into() }).unwrap();
    net.add(Element::Chamber { node: rear, volume: 0.15 }).unwrap();
    let freqs = acoustics::log_frequencies(10.0, 2000.0, 300);
    let sol = net.solve(&freqs, eg).unwrap();
    for (i, &f) in freqs.iter().enumerate() {
        let s = d.source(eg, f);
        let zr = acoustics::radiation_impedance(&air, d.sd, 1, f);
        let u = s.p / (s.z + zr + acoustics::chamber_impedance(&air, 0.15, f));
        assert!(crel(sol.flow[drv][i], u) < 1e-12);
        assert!(crel(sol.flow[rad][i], u) < 1e-12);
        assert!(crel(sol.pressure[front][i], u * zr) < 1e-12);
        assert!(crel(sol.impedance()[i], eg / d.current(eg, s.zeb, u)) < 1e-12);
    }
}

#[test]
fn duct_matches_closed_form_even_at_half_wavelength() {
    // L = 1 m is half a wavelength at 171.5 Hz: B = 0 there, so the duct has no admittance matrix.
    let (air, d, eg) = (Air::default(), lf18g401(), 2.83);
    let mut net = Network::new(air);
    let (throat, mouth) = (net.node(), net.node());
    let drv = net.add(Element::Driver { front: throat, rear: GROUND, driver: d, count: 1 }).unwrap();
    net.add(Element::Duct { a: throat, b: mouth, area: 0.05, length: 1.0 }).unwrap();
    let rad = net.add(Element::Radiator { node: mouth, area: 0.05, count: 1, name: "mouth".into() }).unwrap();
    let freqs = [20.0, 171.5, 343.0, 400.0];
    let sol = net.solve(&freqs, eg).unwrap();
    for (i, &f) in freqs.iter().enumerate() {
        let (s, t) = (d.source(eg, f), acoustics::duct(&air, 0.05, 1.0, f));
        let zr = acoustics::radiation_impedance(&air, 0.05, 1, f);
        let u_in = s.p / (s.z + (t.a * zr + t.b) / (t.c * zr + t.d));
        assert!(crel(sol.flow[drv][i], u_in) < 1e-12, "{f} Hz");
        assert!(crel(sol.flow[rad][i], u_in / (t.c * zr + t.d)) < 1e-12, "{f} Hz");
    }
}

#[test]
fn series_branch_matches_closed_form() {
    let (air, d, eg) = (Air::default(), lf18g401(), 2.83);
    let (r, m, c) = (2e3, 15.0, 2e-6);
    let mut net = Network::new(air);
    let (front, inner) = (net.node(), net.node());
    let drv = net.add(Element::Driver { front, rear: GROUND, driver: d, count: 1 }).unwrap();
    net.add(Element::Branch { a: front, b: inner, resistance: r, mass: m, compliance: Some(c) }).unwrap();
    net.add(Element::Chamber { node: inner, volume: 0.05 }).unwrap();
    let freqs = acoustics::log_frequencies(10.0, 500.0, 50);
    let sol = net.solve(&freqs, eg).unwrap();
    for (i, &f) in freqs.iter().enumerate() {
        let w = 2.0 * std::f64::consts::PI * f;
        let z = C64::new(r, w * m) + 1.0 / C64::new(0.0, w * c) + acoustics::chamber_impedance(&air, 0.05, f);
        let s = d.source(eg, f);
        assert!(crel(sol.flow[drv][i], s.p / (s.z + z)) < 1e-12);
    }
}

#[test]
fn driver_count_equals_separate_drivers() {
    let d = lf18g401();
    let build = |merged: bool| {
        let mut net = Network::default();
        let (front, rear) = (net.node(), net.node());
        if merged {
            net.add(Element::Driver { front, rear, driver: d, count: 2 }).unwrap();
        } else {
            for _ in 0..2 {
                net.add(Element::Driver { front, rear, driver: d, count: 1 }).unwrap();
            }
        }
        net.add(Element::Chamber { node: rear, volume: 0.2 }).unwrap();
        net.add(Element::Radiator { node: front, area: 0.3, count: 1, name: "front".into() }).unwrap();
        net.solve(&[20.0, 50.0, 200.0], 2.83).unwrap()
    };
    let (one, two) = (build(true), build(false));
    for i in 0..3 {
        assert!(crel(one.flow[0][i], two.flow[0][i] + two.flow[1][i]) < 1e-12);
        assert!(crel(one.impedance()[i], two.impedance()[i]) < 1e-12);
    }
}

#[test]
fn rejects_invalid_networks() {
    let d = lf18g401();
    let mut net = Network::default();
    let a = net.node();
    assert_eq!(net.add(Element::Chamber { node: 5, volume: 0.1 }), Err(Error::UnknownNode(5)));
    assert!(matches!(net.add(Element::Chamber { node: GROUND, volume: 0.1 }), Err(Error::InvalidElement(_))));
    assert!(matches!(net.add(Element::Duct { a, b: a, area: 0.1, length: 1.0 }), Err(Error::InvalidElement(_))));
    assert!(matches!(net.add(Element::Chamber { node: a, volume: -1.0 }), Err(Error::InvalidElement(_))));
    assert_eq!(net.solve(&[10.0], 1.0), Err(Error::NoDriver));

    net.add(Element::Driver { front: a, rear: GROUND, driver: d, count: 1 }).unwrap();
    net.add(Element::Radiator { node: a, area: 0.1, count: 1, name: "out".into() }).unwrap();
    assert!(matches!(
        net.add(Element::Radiator { node: a, area: 0.1, count: 1, name: "out".into() }),
        Err(Error::InvalidElement(_))
    ));
    assert_eq!(net.solve(&[20.0, 10.0], 1.0), Err(Error::InvalidFrequencies));
    assert_eq!(net.solve(&[10.0], 0.0), Err(Error::InvalidVoltage));

    let (b, c) = (net.node(), net.node());
    assert_eq!(net.solve(&[10.0], 1.0), Err(Error::UnconnectedNode(b)));
    net.add(Element::Branch { a: b, b: c, resistance: 1.0, mass: 0.0, compliance: None }).unwrap();
    assert_eq!(net.solve(&[10.0], 1.0), Err(Error::Singular(10.0)));
}

#[test]
fn unwrap_and_gradient_match_numpy() {
    let got = unwrap(&[0.0, 3.0, 6.5, -3.0, -0.5, std::f64::consts::PI, 0.0]);
    let want = [0.0, 3.0, 0.21681469282041377, 3.2831853071795862, 5.783185307179586, std::f64::consts::PI, 0.0];
    assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-15), "{got:?}");
    let got = gradient(&[2.0, -1.0, 0.5, 4.0, 3.0], &[1.0, 1.5, 3.0, 3.2, 7.0]);
    let want = [-6.0, -4.25, 15.558823529411747, 16.611842105263143, -0.2631578947368421];
    assert!(got.iter().zip(want).all(|(g, w)| rel(*g, w) < 1e-14), "{got:?}");
}
