//! Brass Heavens engine: a deterministic simulation of the orrery. No I/O, no clock, no unseeded
//! randomness — the game, the replay viewer and the balance bot all run the same code.

pub mod decimal;
pub mod jsmath;

#[cfg(test)]
mod tests {
    #[test]
    fn builds() {}
}
