use anchor_lang::prelude::*;

use crate::error::FaucetError;

#[account]
#[derive(InitSpace)]
pub struct Faucet {
    pub authority: Pubkey,
    pub amount: u64,
    pub cooldown: i64,
    pub max_per_wallet: u64,
    pub bump: u8,
    pub mint_bump: u8,
}

impl Faucet {
    pub fn set_rules(&mut self, amount: u64, cooldown: i64, max_per_wallet: u64) -> Result<()> {
        require!(amount > 0 && cooldown > 0, FaucetError::InvalidRules);
        require!(max_per_wallet >= amount, FaucetError::InvalidRules);

        self.amount = amount;
        self.cooldown = cooldown;
        self.max_per_wallet = max_per_wallet;
        Ok(())
    }
}
