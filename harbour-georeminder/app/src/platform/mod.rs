//! Platform adapters. Everything that can be tested on the host lives here;
//! Nemo notifications and KeepAlive stay on the QML side (M6) because those
//! APIs were already proven in the other Sailfish projects.

pub mod gps;
pub mod location;
pub mod notify;
pub mod storage;
