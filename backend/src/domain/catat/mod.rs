//! Catat: one Simpan saves a batch of typed lines (sales, restocks, product
//! creates and deletes) atomically. `ops` validates the lines, `plan` resolves
//! product names across the batch into an executable plan.

pub mod ops;
pub mod plan;
