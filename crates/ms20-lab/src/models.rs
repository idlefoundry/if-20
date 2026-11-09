//! ngspice cards generated only from ms20-circuit's typed device parameters.
//! Amplifiers and comparators are always powered; there is no power-on activation law.
//! Amplifier pins are plus, minus, out, V+, V-. CMOS gates use input(s), out, VDD, VSS.

use ms20_circuit::devices::{self as dv, Bjt, Cmos, CmosKind, Comparator, Diode, Jfet, OpAmp};
use std::fmt::Write;

pub fn bjt(m: &Bjt) -> String {
    format!(
        ".model {n} {kind} (IS={is:e} BF={bf:e} BR={br:e} VAF={vaf:e} IKF={ikf:e} RB={rb:e} RE={re:e} RC={rc:e} CJE={cje:e} VJE={vje:e} MJE={mje:e} CJC={cjc:e} VJC={vjc:e} MJC={mjc:e} TF={tf:e} TR={tr:e} TNOM={t})\n",
        n = m.name,
        kind = if m.pnp { "PNP" } else { "NPN" },
        is = m.is,
        bf = m.bf,
        br = m.br,
        vaf = m.vaf,
        ikf = m.ikf,
        rb = m.rb,
        re = m.re,
        rc = m.rc,
        cje = m.cje,
        vje = m.vje,
        mje = m.mje,
        cjc = m.cjc,
        vjc = m.vjc,
        mjc = m.mjc,
        tf = m.tf,
        tr = m.tr,
        t = dv::TEMP_C
    )
}

pub fn diode(d: &Diode) -> String {
    let mut s = format!(
        ".model {} D (IS={:e} N={:e} RS={:e} CJO={:e} TT={:e} TNOM={}",
        d.name,
        d.is,
        d.n,
        d.rs,
        d.cjo,
        d.tt,
        dv::TEMP_C
    );
    if d.bv.is_finite() {
        write!(s, " BV={:e} IBV={:e}", d.bv, d.ibv).expect("write a string");
    }
    s.push_str(")\n");
    s
}

pub fn jfet(j: &Jfet) -> String {
    let ohmic = j
        .ohmic()
        .map(|r| format!(" RD={:e} RS={:e}", r.rd, r.rs))
        .unwrap_or_default();
    format!(
        ".model {} NJF (VTO={:e} BETA={:e} LAMBDA={:e} CGS={:e} CGD={:e} PB={:e} IS={:e}{ohmic} TNOM={})\n",
        j.name,
        j.vto,
        j.beta,
        j.lambda,
        j.cgs,
        j.cgd,
        j.pb,
        j.is,
        dv::TEMP_C
    )
}

// The TR-808's overflow-safe softplus clamp, rather than the archive's diode clamps.
fn softplus(z: &str) -> String {
    format!("(max(({z}),0)+.01*ln(1+exp(-abs({z})/.01)))")
}

/// The TR-808 / SY-1 dominant-pole method; finite output resistance and signed bias currents.
/// No current-limit, noise, overload or power-supply-current fidelity is claimed.
pub fn opamp(o: &OpAmp) -> String {
    let gm = 1e-3;
    let cx = gm / (2.0 * std::f64::consts::PI * o.gbw);
    let hi = softplus(&format!("v(x)-v(vp)+{}", o.vsat_pos));
    let lo = softplus(&format!("v(vn)+{}-v(x)", o.vsat_neg));
    format!(
        ".subckt {name} p n out vp vn\n\
        Ibp p vn {ib:e}\nIbn n vn {ib:e}\n\
        Bg 0 x I={{{imax:e}*tanh({gm:e}*(v(p)-v(n))/{imax:e})}}\n\
        Rx x 0 {rx:e}\nCx x 0 {cx:e}\n\
        Bclamp x 0 I={{.01*({hi}-{lo})}}\n\
        Eo internal 0 x 0 1\nRo internal out {rout:e}\n\
        .ends {name}\n",
        name = o.name,
        ib = o.ib,
        imax = o.sr * cx * (1.0 + o.rout / o.sr_load),
        rx = o.a0 / gm,
        rout = o.rout
    )
}

/// Open collector, based on the TR-808 comparator's bounded sink and relaxation state.
/// Pin order: plus, minus, out, VCC, common (never a port named gnd).
pub fn comparator(c: &Comparator) -> String {
    let r = c.tau / 1e-9;
    // Norton form keeps the state's DC conductance during source stepping.
    // At full source strength, Cs * ds/dt = (target - s) / r as before.
    format!(
        ".subckt {name} p n out vp vn\n\
        Ibp vp p {ib:e}\nIbn vp n {ib:e}\n\
        Cp p vn {cin:e}\nCn n vn {cin:e}\n\
        Bs vn s I={{max(.5*(1+tanh((v(n)-v(p))/{w:e})),.5*(1+tanh((min(v(p),v(n))-v(vp)+{top:e})/.05)))/{r:e}}}\n\
        Rs s vn {r:e}\nCs s vn 1n\n\
        Bo out vn I={{{sink:e}*v(s,vn)*tanh(v(out,vn)/{sat:e})}}\n\
        Co out vn {cout:e}\nRleak out vn 1e12\n.ends {name}\n",
        name = c.name,
        ib = c.ib,
        cin = c.cin,
        w = c.vin_width,
        top = c.vcm_top,
        sink = c.isink,
        sat = c.vsat,
        cout = c.cout
    )
}

fn protection(s: &mut String, m: &Cmos, port: &str, gate: &str) {
    writeln!(s, "R{port} {port} {gate} {:e}\nD{port}hi {port} vp {}_PROTECT\nD{port}lo vn {port} {}_PROTECT\nC{port} {gate} vn {:e}\nR{port}leak {gate} vn 1e12",
        m.protection_r, m.name, m.name, m.cin).expect("write a string");
}

fn inverter_stage(s: &mut String, m: &Cmos, id: &str, input: &str, out: &str) {
    writeln!(
        s,
        "Mp{id} {out} {input} vp vp {}_P w=1u l=1u\nMn{id} {out} {input} vn vn {}_N w=1u l=1u",
        m.name, m.name
    )
    .expect("write a string");
}

/// Native six-MOS array or CMOS gate, with rail protection and measured input loading.
/// The square-law channel and internal NAND stages are approximations, not die reconstructions.
pub fn cmos(m: &Cmos) -> String {
    let mut s = format!(
        ".model {n}_N NMOS (LEVEL=1 VTO={vt:e} KP={kp:e} LAMBDA={lambda:e} TOX=100n TNOM={t})\n\
        .model {n}_N2 NMOS (LEVEL=1 VTO={vt:e} KP={kp2:e} LAMBDA={lambda:e} TOX=100n TNOM={t})\n\
        .model {n}_P PMOS (LEVEL=1 VTO={nvt:e} KP={kp:e} LAMBDA={lambda:e} TOX=100n TNOM={t})\n\
        .model {n}_PROTECT D (IS=1e-14 N=1 RS=10 CJO=0 TNOM={t})\n",
        n = m.name,
        vt = m.vto,
        nvt = -m.vto,
        kp = m.kp,
        kp2 = 2.0 * m.kp,
        lambda = m.lambda,
        t = dv::TEMP_C
    );
    match m.kind {
        CmosKind::Array4007 => {
            // Supply pins 14 and 7 are explicitly named vp and vn in their package positions.
            writeln!(
                s,
                ".subckt {} p1 p2 p3 p4 p5 p6 vn p8 p9 p10 p11 p12 p13 vp",
                m.name
            )
            .expect("write a string");
            for (p, g) in [("p3", "g2"), ("p6", "g1"), ("p10", "g3")] {
                protection(&mut s, m, p, g);
            }
            writeln!(
                s,
                "Mp1 p13 g1 vp vp {n}_P w=1u l=1u\nMn1 p8 g1 vn vn {n}_N w=1u l=1u\n\
                Mp2 p1 g2 p2 vp {n}_P w=1u l=1u\nMn2 p5 g2 p4 vn {n}_N w=1u l=1u\n\
                Mp3 p12 g3 p11 vp {n}_P w=1u l=1u\nMn3 p12 g3 p9 vn {n}_N w=1u l=1u",
                n = m.name
            )
            .expect("write a string");
            // A30's assumed channel-pad charge gets its own card; the gate input capacitance
            // already includes protection. Pins 5/9 are NMOS-only: their VSS junction follows
            // the topology, while the VDD diode on these pads remains a modelling choice.
            let pad_model = if m.junction_c == 0.0 {
                format!("{}_PROTECT", m.name)
            } else {
                writeln!(
                    s,
                    ".model {n}_JUNCTION D (IS=1e-14 N=1 RS=10 CJO={cj:e} TNOM={t})",
                    n = m.name,
                    cj = m.junction_c,
                    t = dv::TEMP_C
                )
                .expect("write a string");
                format!("{}_JUNCTION", m.name)
            };
            for pad in ["p1", "p2", "p4", "p5", "p8", "p9", "p11", "p12", "p13"] {
                writeln!(
                    s,
                    "D{pad}hi {pad} vp {pad_model}\nD{pad}lo vn {pad} {pad_model}"
                )
                .expect("write a string");
            }
        }
        CmosKind::Inverter => {
            writeln!(s, ".subckt {} in out vp vn", m.name).expect("write a string");
            protection(&mut s, m, "in", "gate");
            inverter_stage(&mut s, m, "1", "gate", "out");
            writeln!(s, "Cout out vn {:e}", m.cout).expect("write a string");
        }
        CmosKind::Nand => {
            writeln!(s, ".subckt {} a b out vp vn", m.name).expect("write a string");
            protection(&mut s, m, "a", "ga");
            protection(&mut s, m, "b", "gb");
            writeln!(
                s,
                "Mp1 nand ga vp vp {n}_P w=1u l=1u\nMp2 nand gb vp vp {n}_P w=1u l=1u\n\
                Mn1 nand ga series vn {n}_N2 w=1u l=1u\nMn2 series gb vn vn {n}_N2 w=1u l=1u\n\
                Cseries series vn {co:e}\nRseries series vn 1e12\nCnand nand vn {co:e}",
                n = m.name,
                co = m.cout
            )
            .expect("write a string");
            inverter_stage(&mut s, m, "buf1", "nand", "buffer");
            inverter_stage(&mut s, m, "buf2", "buffer", "out");
            writeln!(
                s,
                "Cbuffer buffer vn {co:e}\nCout out vn {co:e}",
                co = m.cout
            )
            .expect("write a string");
        }
    }
    writeln!(s, ".ends {}", m.name).expect("write a string");
    s
}

/// The library for a build: `library`, and the KLM-307's cards when its filters are built (D93).
pub fn library_for(build: ms20_circuit::circuit::Build) -> String {
    library() + &klm307_cards(build)
}
/// The KLM-307's cards when `build` has its filters, else nothing.
pub fn klm307_cards(build: ms20_circuit::circuit::Build) -> String {
    let mut s = String::new();
    if build.filters == ms20_circuit::circuit::Filters::Klm307 {
        s.push_str("* KLM-307 filters: ms20-circuit::devices::KLM307_BJTS and KLM307_DIODES\n");
        for m in dv::KLM307_BJTS {
            s.push_str(&bjt(m));
        }
        for m in dv::KLM307_DIODES {
            s.push_str(&diode(m));
        }
    }
    s
}

/// The library for all devices used by the voice, including provisional null and optical laws.
pub fn library() -> String {
    let mut s = String::from("* MS-20 devices: ms20-circuit::devices, components.md\n");
    for m in dv::BJTS {
        s.push_str(&bjt(m));
    }
    for m in dv::DIODES {
        s.push_str(&diode(m));
    }
    s.push_str(&diode(&dv::DRECTIFIER));
    for m in dv::REGULATORS {
        s.push_str(&regulator(m));
    }
    for m in dv::JFETS {
        s.push_str(&jfet(m));
    }
    for m in dv::OPAMPS {
        s.push_str(&opamp(m));
    }
    for m in dv::COMPARATORS {
        s.push_str(&comparator(m));
    }
    for m in dv::CMOS {
        s.push_str(&cmos(m));
    }
    s.push_str(".subckt Q2SC1583PAIR b1 c1 e c2 b2\nQ1 c1 b1 e Q2SC1583\nQ2 c2 b2 e Q2SC1583\n.ends Q2SC1583PAIR\n");
    for m in dv::NULL_PORTS {
        writeln!(s,".subckt {n} p n out vp vn null1 null5\n\
            Breference reference vn V={{{refv}}}\nRnull1 null1 reference {r:e}\nRnull5 null5 reference {r:e}\n\
            Boffset effective p V={{{k:e}*(v(null1)-v(null5))}}\nXmain effective n out vp vn {amp}\n.ends {n}",
            n=m.name,refv=m.reference_above_vn,r=m.rleg,k=m.coupling,amp=m.opamp.name).expect("write a string");
    }
    let p = dv::HTV_PHOTO;
    // D30 supersedes D26: smooth LED half-wave at 1e-11 A, with zero drive at zero current.
    // The light law's 1e-4 base bounds its derivative, and subtracting its dark value
    // leaves exactly the declared dark conductance when the light state is zero.
    // Norton form keeps the state's physical DC conductance during source stepping.
    writeln!(
        s,
        ".subckt {n} an cat p1 p2\nVsense an led 0\nDled led cat {led}\n\
        Blight 0 light I={{((i(Vsense)+sqrt(i(Vsense)^2+1e-22))/2-5e-12)/({i:e}*{tau:e})}}\nRlight light 0 {tau:e}\nClight light 0 1\n\
        Bphoto p1 p2 I={{v(p1,p2)*(1/{dark:e}+((1e-4+(v(light)+sqrt(v(light)^2+1e-12))/2)^{exp}-(1e-4+5e-7)^{exp})/{lit:e})}}\n.ends {n}",
        n = p.name,
        led = p.led.name,
        i = p.reference_i,
        tau = p.tau,
        dark = p.dark_r,
        exp = p.exponent,
        lit = p.lit_r
    )
    .expect("write a string");
    s
}

/// Input, common, output. The series pass current flows from the actual input
/// to the output; the quiescent branch returns to common. No ideal output supply
/// creates load current independently of the reservoir.
/// The 1 Mohm excess-current slope approximates a limit with a finite derivative.
/// Positive foldback between the two printed current anchors is inferred. This
/// model does not claim reverse-current, thermal, noise or stability behaviour.
pub fn regulator(r: &dv::Regulator) -> String {
    let sign = if r.negative { -1.0 } else { 1.0 };
    format!(
        ".subckt {name} input common out\n\
        Eline probe common input common {sign}\nRline probe state 1k\nCline state common {cap:e}\n\
        Btarget target common V={{min(max({sign}*v(input,common)-{drop},0),\
        {voltage}+{resistance}*{reference}+{dc}*(v(state,common)-{nominal})+\
        {ac}*({sign}*v(input,common)-v(state,common)))}}\n\
        Bpass input internal V={{v(input,common)-{sign}*v(target,common)+{resistance}*i(Vsense)+\
        {sign}*1e6*max({sign}*i(Vsense)-({short}+({peak}-{short})*min(max({sign}*v(out,common)/{voltage},0),1)),0)}}\n\
        Vsense internal out 0\n\
        Bquiescent input common I={{{sign}*{iq}*min(max({sign}*v(input,common),0),1)}}\n\
        Ranchor out common 1e12\n.ends {name}\n",
        name = r.name,
        cap = r.line_tau / 1e3,
        drop = r.dropout,
        voltage = r.voltage,
        resistance = r.load_r,
        reference = r.reference_load,
        dc = r.line_gain,
        nominal = r.input_nominal,
        ac = r.ripple_gain,
        short = r.short_current,
        peak = r.peak_current,
        iq = r.quiescent,
    )
}
