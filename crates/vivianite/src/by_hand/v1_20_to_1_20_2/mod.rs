//! Clients since 1.20.2 want to be configured before they play, which older servers know nothing of. So the step does it itself, and
//! keeps what the server sends meanwhile.

pub(crate) mod bridge;
pub(crate) mod effects;
