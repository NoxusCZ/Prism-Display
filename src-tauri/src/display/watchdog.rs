use std::{
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
#[derive(Clone)]
pub struct Watchdog {
    start: Instant,
    last: Arc<AtomicU64>,
    pub stopped: Arc<AtomicBool>,
}
impl Watchdog {
    pub fn start() -> Self {
        let w = Self {
            start: Instant::now(),
            last: Arc::default(),
            stopped: Arc::default(),
        };
        let task = w.clone();
        tauri::async_runtime::spawn(async move {
            while !task.stopped.load(Ordering::Acquire) {
                tokio::time::sleep(Duration::from_millis(20)).await;
                if task.start.elapsed().as_millis() as u64
                    >= task.last.load(Ordering::Acquire) + 2000
                {
                    task.stop()
                }
            }
        });
        w
    }
    pub fn ack(&self) {
        self.last
            .store(self.start.elapsed().as_millis() as u64, Ordering::Release)
    }
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Release)
    }
}
