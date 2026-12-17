use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token::{mint_to, Mint, MintTo, Token, TokenAccount},
};

use crate::{constants::*, error::FaucetError, state::*};

#[derive(Accounts)]
pub struct Claim<'info> {
    #[account(mut)]
    pub claimer: Signer<'info>,
    #[account(
        seeds = [FAUCET_SEED, faucet.authority.as_ref()],
        bump = faucet.bump,
    )]
    pub faucet: Account<'info, Faucet>,
    #[account(
        mut,
        seeds = [MINT_SEED, faucet.key().as_ref()],
        bump = faucet.mint_bump,
    )]
    pub mint: Account<'info, Mint>,
    #[account(
        init_if_needed,
        payer = claimer,
        space = 8 + ClaimRecord::INIT_SPACE,
        seeds = [CLAIM_SEED, faucet.key().as_ref(), claimer.key().as_ref()],
        bump,
    )]
    pub claim_record: Account<'info, ClaimRecord>,
    #[account(
        init_if_needed,
        payer = claimer,
        associated_token::mint = mint,
        associated_token::authority = claimer,
    )]
    pub claimer_ata: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handle_claim(ctx: Context<Claim>) -> Result<()> {
    let faucet = &ctx.accounts.faucet;
    let record = &mut ctx.accounts.claim_record;
    let now = Clock::get()?.unix_timestamp;
    let first_claim = record.total_claimed == 0;
    require!(
        first_claim || now >= record.last_claim + faucet.cooldown,
        FaucetError::TooSoon
    );

    let total = record.total_claimed + faucet.amount;
    require!(total <= faucet.max_per_wallet, FaucetError::LimitReached);

    record.last_claim = now;
    record.total_claimed = total;

    let signer_seeds: &[&[u8]] = &[FAUCET_SEED, faucet.authority.as_ref(), &[faucet.bump]];
    let cpi_accounts = MintTo {
        mint: ctx.accounts.mint.to_account_info(),
        to: ctx.accounts.claimer_ata.to_account_info(),
        authority: faucet.to_account_info(),
    };
    mint_to(
        CpiContext::new(ctx.accounts.token_program.key(), cpi_accounts)
            .with_signer(&[signer_seeds]),
        faucet.amount,
    )
}
