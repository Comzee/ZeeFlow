// SPDX-License-Identifier: MIT
//! By name, as the host makes them; and nothing on the audio path asks for memory.

use dsp_api::{Group, Kind, Registry, Setup};
use dsp_dither_follow::{Mode, RATES, register};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;
thread_local!(static ASKED: Cell<usize> = const { Cell::new(0) });
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ASKED.with(|n| n.set(n.get() + 1));
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        ASKED.with(|n| n.set(n.get() + 1));
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static MEMORY: Counting = Counting;

fn registry() -> Registry {
    let mut r = Registry::new();
    register(&mut r);
    r
}

#[test]
fn both_are_made_where_they_say() {
    let r = registry();
    assert_eq!(r.names(Kind::Quantiser), ["hearing-16", "music-16"]);
    for mode in Mode::ALL {
        let (make, about) = (r.quantiser(mode.name()).unwrap(), r.about(Kind::Quantiser, mode.name()).unwrap());
        assert!(about.group == Group::Shaper && !about.recommended && about.ns_per_sample.is_some());
        let offers = about.offers.as_ref().unwrap();
        for rate_hz in [0, 1, 8000, 32_000, 44_099, 44_100, 48_000, 64_000, 88_200, 96_000, 176_400, 192_000, 352_800, 384_000, 705_600, u32::MAX] {
            for channels in [0, 1, 2, 6] {
                let made = make(&Setup { rate_hz, bits: 16, channels });
                assert_eq!(made.as_ref().map(|m| m.len()), RATES.contains(&rate_hz).then_some(channels), "{rate_hz}");
                assert_eq!(offers(rate_hz, rate_hz), made.is_some());
            }
        }
        for bits in 0..40 {
            let made = make(&Setup { rate_hz: 44_100, bits, channels: 1 });
            assert_eq!(made.map(|m| m[0].bits()), (16..=32).contains(&bits).then_some(bits));
        }
    }
}

#[test]
fn no_memory_is_asked_for_after_the_start() {
    for rate_hz in RATES {
        for mode in Mode::ALL {
            let mut made = registry().quantiser(mode.name()).unwrap()(&Setup { rate_hz, bits: 16, channels: 2 }).unwrap();
            let x: Vec<f64> = (0..20_000).map(|i| (i as f64 * 0.01).sin() * (i % 7) as f64 * 0.1).collect();
            let mut words = vec![0; x.len()];
            let before = ASKED.with(|n| n.get());
            for q in &mut made {
                q.process(&x, &mut words);
                q.reset();
                q.process(&[], &mut []);
                q.process(&[f64::NAN; 3], &mut words[..3]);
            }
            assert_eq!(ASKED.with(|n| n.get()), before, "{} {rate_hz}", mode.name());
        }
    }
}
