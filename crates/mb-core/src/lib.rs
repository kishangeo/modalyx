//! Numerical engine for EPMA phase mass balance, Fe deficit and Fe restoration.
//! No file or interface code: everything here also compiles to WebAssembly.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

pub mod balance;
pub mod bse;
pub mod charge;
pub mod cipw;
pub mod comp;
pub mod formula;
pub mod jeol;
pub mod mc;
pub mod mineral;
pub mod phaseid;
pub mod project;
pub mod qc;
pub mod restore;
pub mod solve;
