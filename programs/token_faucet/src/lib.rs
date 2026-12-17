pub mod constants;
pub mod error;
pub mod instructions;
pub mod state;

use anchor_lang::prelude::*;

pub use constants::*;
pub use instructions::*;
pub use state::*;

declare_id!("AR8sShD8m16ubm5zGmipXx8Np2VEXmbTjLQruCTmk8Gu");

#[program]
pub mod token_faucet {
    use super::*;

    pub fn create_faucet(
        ctx: Context<CreateFaucet>,
        amount: u64,
        cooldown: i64,
        max_per_wallet: u64,
    ) -> Result<()> {
        handle_create_faucet(ctx, amount, cooldown, max_per_wallet)
    }

    pub fn claim(ctx: Context<Claim>) -> Result<()> {
        handle_claim(ctx)
    }

    pub fn update_faucet(
        ctx: Context<UpdateFaucet>,
        amount: u64,
        cooldown: i64,
        max_per_wallet: u64,
    ) -> Result<()> {
        handle_update_faucet(ctx, amount, cooldown, max_per_wallet)
    }
}
