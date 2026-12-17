use ms20_lab::{convergence, measurements, note, voice};
use serde_json::json;
use std::{fs,path::Path};
fn main() {
 let root=Path::new("docs/work/convergence-study");
 for case in [convergence::Case::Plain,convergence::Case::LowPassOscillation] {
  let out=root.join(format!("L0-{}",case.id()));
  let mut plots=plugin_kit_spice::parse_raw(&fs::read(out.join("plot0.raw")).unwrap()).unwrap();
  assert_eq!(plots.len(),1);let p=plots.remove(0);
  voice::validate_with_step(&p,0.3,4e-6).unwrap();
  let setup=case.setup();let time=p.get("time").unwrap();
  let mut windows=Vec::new();
  for (id,start,end) in [("before-key",voice::PREVIOUS_NOTE_RELEASED,setup.key_on_seconds),("steady",setup.key_on_seconds+0.06,setup.key_on_seconds+setup.key_duration_seconds-0.005),("after-key",setup.key_on_seconds,setup.key_on_seconds+setup.key_duration_seconds),("full",0.,0.3)] {
   let a=time.partition_point(|t|*t<start);let b=time.partition_point(|t|*t<=end);assert!(b>a+1);
   let mut nodes=serde_json::Map::new();
   for node in ["vco1_ramp","vco2_ramp","lp_out","signal_output","mixed","to_vcf","hp_out","filter_negative"] {
    let y=p.get(node).unwrap();assert_eq!(y.len(),time.len());assert!(y.iter().all(|v|v.is_finite()));
    let t=&time[a..b];let y=&y[a..b];
    let lo=y.iter().copied().fold(f64::INFINITY,f64::min);let hi=y.iter().copied().fold(f64::NEG_INFINITY,f64::max);
    let crossings=plugin_kit_spice::crossings(t,y,(lo+hi)/2.,true);
    let measured=measurements::ramp_pitch(&p,node,start,end);
    let positive_steps=y.windows(2).filter(|w|w[1]>w[0]).count();
    let largest_increase=y.windows(2).map(|w|w[1]-w[0]).fold(0.0,f64::max);
    nodes.insert(node.into(),json!({"first_volts":y[0],"last_volts":y[y.len()-1],"minimum_volts":lo,"maximum_volts":hi,"swing_volts":hi-lo,"rising_midrange_crossings":crossings,"positive_steps":positive_steps,"largest_increase_volts":largest_increase,"period_measure":measured}));
   }
   windows.push(json!({"window":id,"start_seconds":start,"end_seconds":end,"nodes":nodes}));
  }
  note::write_json(&out.join("trace-evidence.json"),&json!({"machine":"lab-linux","ngspice":"ngspice-47","source":"retained native plot0.raw, no transient rerun","case":case,"windows":windows})).unwrap();
  let evidence=&windows[1]["nodes"];
  for node in ["vco1_ramp","vco2_ramp","lp_out","signal_output"] {println!("{} steady {node}: {}",case.id(),evidence[node]);}
 }
}
