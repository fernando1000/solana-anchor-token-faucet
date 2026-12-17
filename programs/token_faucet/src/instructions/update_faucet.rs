use anchor_lang::prelude::*;

use crate::{constants::*, state::*};

#[derive(Accounts)]
pub struct UpdateFaucet<'info> {
    pub authority: Signer<'info>,
    #[account(
        mut,
        seeds = [FAUCET_SEED, authority.key().as_ref()],
        bump = faucet.bump,
    )]
    pub faucet: Account<'info, Faucet>,
}

pub fn handle_update_faucet(
    ctx: Context<UpdateFaucet>,
    amount: u64,
    cooldown: i64,
    max_per_wallet: u64,
) -> Result<()> {
    ctx.accounts
        .faucet
        .set_rules(amount, cooldown, max_per_wallet)
}
