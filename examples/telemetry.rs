// idioma: Rust 2021, arquivo: examples/telemetry.rs, alvo: Windows 11 x64
use std::time::Instant;

fn main() {
    for i in 0..5 {
        let inicio = Instant::now();
        let t = thermalstrike::telemetry::ler();
        println!(
            "tick {i}: {:?} | temp={:?} potencia={:?} clock={} carga={}",
            inicio.elapsed(), t.temp, t.potencia, t.clock, t.carga
        );
        std::thread::sleep(std::time::Duration::from_millis(1000));
    }
}
