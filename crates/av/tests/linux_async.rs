#![cfg(all(
    target_os = "linux",
    target_env = "gnu",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
const INVALID: i32 = -23;
#[path = "../../collections-runtime/src/async_port.rs"]
mod async_port;
use async_port::*;
use std::{
    sync::atomic::{AtomicU8, Ordering},
    thread,
    time::{Duration, Instant},
};

#[test]
fn terminal_states_and_reuse() {
    unsafe {
        let (mut status, mut value) = (1, 2);
        let cancelled = -2147483641;
        let free = ace_async_port_free_count();
        assert_eq!(free, 256);
        let late = ace_async_port_late_dropped_count();
        let a = ace_async_port_open();
        let flag = ace_async_port_cancel_flag_ptr(a).cast::<AtomicU8>();
        assert_eq!((*flag).load(Ordering::Acquire), 0);
        let start = Instant::now();
        assert_eq!(
            ace_async_port_wait(a, 15, &mut status, &mut value),
            cancelled
        );
        assert!(start.elapsed() >= Duration::from_millis(15));
        assert_eq!((status, value), (1, 2));
        assert_eq!((*flag).load(Ordering::Acquire), 1);
        assert_eq!(ace_async_port_free_count(), free - 1);
        let b = ace_async_port_open();
        assert_ne!(a & 255, b & 255);
        ace_async_port_complete(a, 0, 999);
        let c = ace_async_port_open();
        assert_eq!(a & 255, c & 255);
        assert_ne!(a, c);
        assert!(ace_async_port_cancel_flag_ptr(a).is_null());
        ace_async_port_complete(a, 0, 999);
        ace_async_port_cancel(a);
        let worker = thread::spawn(move || {
            thread::sleep(Duration::from_millis(5));
            ace_async_port_complete(b, -7, 44);
            ace_async_port_complete(b, 0, 999);
            ace_async_port_cancel(b);
            ace_async_port_complete(c, 0, 33);
        });
        assert_eq!(ace_async_port_wait(b, -1, &mut status, &mut value), 0);
        assert_eq!((status, value), (-7, 44));
        worker.join().unwrap();
        assert_eq!(ace_async_port_wait(c, 0, &mut status, &mut value), 0);
        assert_eq!((status, value), (0, 33));
        assert_eq!(ace_async_port_late_dropped_count(), late + 3);
        assert_eq!(ace_async_port_free_count(), free);
        let d = ace_async_port_open();
        let worker = thread::spawn(move || {
            thread::sleep(Duration::from_millis(5));
            ace_async_port_cancel(d);
        });
        let start = Instant::now();
        assert_eq!(
            ace_async_port_wait(d, 3000, &mut status, &mut value),
            cancelled
        );
        assert!(start.elapsed() < Duration::from_secs(2));
        worker.join().unwrap();
        assert_eq!(ace_async_port_free_count(), free - 1);
        ace_async_port_complete(d, 0, 999);
        assert_eq!(ace_async_port_late_dropped_count(), late + 4);
        assert_eq!(ace_async_port_free_count(), free);
        let ids: Vec<_> = (0..free).map(|_| ace_async_port_open()).collect();
        assert!(!ids.contains(&0));
        assert_eq!(ace_async_port_open(), 0);
        for id in ids {
            ace_async_port_abort_submit(id);
        }
        assert_eq!(ace_async_port_free_count(), free);
    }
}
