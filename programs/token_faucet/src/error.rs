use anchor_lang::prelude::*;

#[error_code]
pub enum FaucetError {
    #[msg("The rules of this faucet make no sense")]
    InvalidRules,
    #[msg("Too soon: wait for the cooldown to end")]
    TooSoon,
    #[msg("Limit reached: this wallet already took its share")]
    LimitReached,
}
