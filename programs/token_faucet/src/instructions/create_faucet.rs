use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token};

use crate::{constants::*, state::*};

#[derive(Accounts)]
pub struct CreateFaucet<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,
    #[account(
        init,
        payer = authority,
        space = 8 + Faucet::INIT_SPACE,
        seeds = [FAUCET_SEED, authority.key().as_ref()],
        bump,
    )]
    pub faucet: Account<'info, Faucet>,
    #[account(
        init,
        payer = authority,
        seeds = [MINT_SEED, faucet.key().as_ref()],
        bump,
        mint::decimals = DECIMALS,
        mint::authority = faucet,
    )]
    pub mint: Account<'info, Mint>,
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

pub fn handle_create_faucet(
    ctx: Context<CreateFaucet>,
    amount: u64,
    cooldown: i64,
    max_per_wallet: u64,
) -> Result<()> {
    let faucet = &mut ctx.accounts.faucet;
    faucet.authority = ctx.accounts.authority.key();
    faucet.bump = ctx.bumps.faucet;
    faucet.mint_bump = ctx.bumps.mint;
    faucet.set_rules(amount, cooldown, max_per_wallet)
}
