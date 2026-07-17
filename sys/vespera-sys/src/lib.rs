#![no_std]
#![allow(non_upper_case_globals, non_camel_case_types, non_snake_case, dead_code)]

pub mod sysstd {
    include!(concat!(env!("OUT_DIR"), "/sysstd.rs"));
}
pub mod stdio {
    include!(concat!(env!("OUT_DIR"), "/stdio.rs"));
}
pub mod stdlib {
    include!(concat!(env!("OUT_DIR"), "/stdlib.rs"));
}
pub mod string {
    include!(concat!(env!("OUT_DIR"), "/string.rs"));
}
pub mod errno {
    include!(concat!(env!("OUT_DIR"), "/errno.rs"));
}
pub mod futex {
    include!(concat!(env!("OUT_DIR"), "/futex.rs"));
}
pub mod stat {
    include!(concat!(env!("OUT_DIR"), "/stat.rs"));
}
pub mod fflags {
    include!(concat!(env!("OUT_DIR"), "/fflags.rs"));
}
pub mod dirent {
    include!(concat!(env!("OUT_DIR"), "/dirent.rs"));
}
pub mod unit {
    include!(concat!(env!("OUT_DIR"), "/unit.rs"));
}
pub mod time {
    include!(concat!(env!("OUT_DIR"), "/time.rs"));
}
pub mod signal {
    include!(concat!(env!("OUT_DIR"), "/signal.rs"));
}
pub mod poll {
    include!(concat!(env!("OUT_DIR"), "/poll.rs"));
}
pub mod termios {
    include!(concat!(env!("OUT_DIR"), "/termios.rs"));
}
pub mod realm {
    include!(concat!(env!("OUT_DIR"), "/realm.rs"));
}
pub mod channel {
    include!(concat!(env!("OUT_DIR"), "/channel.rs"));
}
pub mod vbus {
    include!(concat!(env!("OUT_DIR"), "/vbus.rs"));
}

pub mod mman {
    include!(concat!(env!("OUT_DIR"), "/sys/mman.rs"));
}

pub mod shm {
    include!(concat!(env!("OUT_DIR"), "/sys/shm.rs"));
}

pub mod mice {
    include!(concat!(env!("OUT_DIR"), "/vespera/dev/mice.rs"));
}

pub mod crepusculum {
    include!(concat!(env!("OUT_DIR"), "/crepusculum_protocol.rs"));
}