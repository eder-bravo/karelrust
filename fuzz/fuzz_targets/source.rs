#![no_main]
libfuzzer_sys::fuzz_target!(|data: &[u8]| karel_fuzz::source(data));
