use std::sync::atomic::AtomicUsize;

pub static ORIGINAL_WNDPROC: AtomicUsize = AtomicUsize::new(0);

//This socket is used to send input data to any overlay that
//cares to listen to this port.
pub const UDPADDR: &str = "127.0.0.1:49152";
