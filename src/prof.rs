use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

pub static READS: AtomicU64 = AtomicU64::new(0);

#[derive(Default)]
pub struct Prof {
    acc: HashMap<&'static str, (Duration, u64)>,
    polls: u32,
}

impl Prof {
    pub fn timed<T>(&mut self, label: &'static str, f: impl FnOnce() -> T) -> T {
        let (r0, t0) = (READS.load(Relaxed), Instant::now());
        let out = f();
        let e = self.acc.entry(label).or_default();
        e.0 += t0.elapsed();
        e.1 += READS.load(Relaxed) - r0;
        out
    }
    pub fn tick(&mut self) {
        self.polls += 1;
        if self.polls % 50 != 0 {
            return;
        }
        for (label, (d, n)) in self.acc.drain() {
            println!(
                "{label:<10} {:>7.2} ms/poll  {:>5} reads/poll",
                d.as_secs_f64() * 1000.0 / 50.0,
                n / 50
            );
        }
    }
}
