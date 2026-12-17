use anchor_lang::prelude::*;

#[account]
#[derive(InitSpace)]
pub struct ClaimRecord {
    pub last_claim: i64,
    pub total_claimed: u64,
}
