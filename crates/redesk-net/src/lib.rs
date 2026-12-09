//! Serverless P2P networking: QUIC transport, mDNS LAN discovery, STUN hole punching, P2P auth, and chunked file transfer.

pub mod auth;
pub mod dialer;
pub mod discovery;
pub mod file_transfer;
pub mod stun;
pub mod transport;
