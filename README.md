# Token Faucet on Solana (Anchor + Rust)

A faucet that gives free test tokens to any wallet, with a cooldown between claims and a limit per wallet. The mint authority is a **PDA**, so no wallet can mint this token directly, not even the one that created it: every new token has to go through the program and its rules. Built with **Anchor 1.2.2** and **Rust**, tested with **LiteSVM**, deployed to **devnet**, and used from a small **React + Vite** front end with a **Codama**-generated client and **@solana/kit**.

![Demo: connecting Phantom, claiming 100 tokens, getting "Too soon" on a second claim, then claiming again after each cooldown until the wallet reaches its limit of 300 on devnet](docs/demo.gif)

**Full video tutorial on YouTube (23 min):** https://youtu.be/nwiPYPpMqrs

---

## What it does

| Instruction     | What happens on-chain |
|-----------------|-----------------------|
| `create_faucet` | Creates the faucet account, with its rules (`amount`, `cooldown`, `max_per_wallet`), and a mint with 6 decimals whose mint authority is the faucet PDA. The creator pays the rent deposits. |
| `claim`         | Checks the cooldown and the limit, updates the wallet's claim record, and mints `amount` tokens to the wallet through a CPI to the Token Program. The claim record and the token account (ATA) are created on the first claim, paid by the claimer. |
| `update_faucet` | Changes the rules. Only the wallet that created the faucet can do it. |

The demo faucet gives 100 tokens per claim, with a 60-second cooldown and a maximum of 300 per wallet.

On devnet:

- Program ID: `AR8sShD8m16ubm5zGmipXx8Np2VEXmbTjLQruCTmk8Gu`
- Faucet: `CsywjbBXdhHBmS3qZHBCVM3bXe4ed4VVwKey6Y7Tgrwb`
- Mint: [`FFmtuj1Lu5BwYaspCabuMGMrSpTzDzkwdSVEEjd9mJFc`](https://explorer.solana.com/address/FFmtuj1Lu5BwYaspCabuMGMrSpTzDzkwdSVEEjd9mJFc?cluster=devnet)

## Who can create tokens?

On Solana, only the **mint authority** of a token can create more of it. If that's a wallet, whoever holds its private key can mint any amount at any time. Here the mint authority is the faucet account, a PDA:

```rust
#[account(
    init,
    payer = authority,
    seeds = [MINT_SEED, faucet.key().as_ref()],
    bump,
    mint::decimals = DECIMALS,
    mint::authority = faucet,
)]
pub mint: Account<'info, Mint>,
```

A PDA has no private key. Only the program that owns the seeds can sign for it, and this program only does that at the end of `claim`, after the checks:

```rust
let signer_seeds: &[&[u8]] = &[FAUCET_SEED, faucet.authority.as_ref(), &[faucet.bump]];
// ...
mint_to(
    CpiContext::new(ctx.accounts.token_program.key(), cpi_accounts)
        .with_signer(&[signer_seeds]),
    faucet.amount,
)
```

The program uses three PDAs:

| Account       | Seeds                         | What it holds |
|---------------|-------------------------------|---------------|
| `Faucet`      | `["faucet", authority]`       | The creator, the rules and the bumps. One faucet per wallet. |
| Mint          | `["mint", faucet]`            | The token itself, owned by the Token Program. |
| `ClaimRecord` | `["claim", faucet, claimer]`  | `last_claim` and `total_claimed` of one wallet in one faucet. |

## The first claim

`claim_record` uses `init_if_needed`, so a new wallet starts with a record full of zeros. The first version of the check was only `now >= last_claim + cooldown`, and a test failed with `TooSoon` on the very first claim: LiteSVM's clock starts at 0, and 0 is not greater than or equal to 0 + 60. On a live cluster the same check would pass, but only by accident, because the Unix timestamp is a huge number. The fix is to handle the first claim explicitly:

```rust
let first_claim = record.total_claimed == 0;
require!(
    first_claim || now >= record.last_claim + faucet.cooldown,
    FaucetError::TooSoon
);
```

## Security checks

- **Mint authority:** the creator can't call the Token Program directly to mint. It fails with "owner does not match".
- **Claim record:** the `seeds` include the claimer's wallet, so nobody can use someone else's record. It fails with `ConstraintSeeds`.
- **Changing the rules:** the faucet's `seeds` include the authority that signs `update_faucet`, so another wallet also fails with `ConstraintSeeds`.
- **Custom errors:** `InvalidRules` (an amount or cooldown that isn't positive, or a limit below one claim), `TooSoon` and `LimitReached`.

**What it can't stop:** the limit is per wallet, and one person can create many wallets. That's fine for free test tokens, but not for something with real value.

## Tests (LiteSVM, in Rust)

The tests run the compiled program inside a fast in-process Solana runtime, with two wallets, Alice (who creates the faucet) and Bob. They move the clock forward instead of waiting:

- `claims_follow_the_rules`: the faucet is the mint authority, a claim fails 59 seconds after the last one and works at 60, the fourth claim hits the limit, and Alice has her own separate limit
- `bob_cannot_use_alices_record`: Bob reaches his limit and tries to claim with Alice's record
- `bob_cannot_update_alices_faucet`
- `limit_below_one_claim_fails`: the rules are rejected and the faucet isn't created
- `alice_cannot_mint_directly`: the creator calls the Token Program herself, and the supply doesn't change

## Project structure

```
programs/token_faucet/
  src/
    lib.rs                    # program entry point and instructions
    constants.rs              # seeds and DECIMALS
    error.rs                  # custom errors
    state/                    # Faucet (with set_rules) and ClaimRecord
    instructions/             # create_faucet, claim, update_faucet
  tests/test_token_faucet.rs  # LiteSVM tests
scripts/create-faucet.ts      # creates the faucet on devnet
app/                          # React + Vite front end
  src/generated/              # client generated from the IDL with Codama
  src/devnet.json             # faucet and mint addresses, written by the script
  src/faucet.ts               # RPC calls and transactions with @solana/kit
  src/FaucetCard.tsx          # the UI: balance, Claim button, countdown, limit
  src/wallet.tsx              # Wallet Standard connect button (Phantom and others)
```

## Running it

### Requirements

- Rust (the toolchain is pinned in `rust-toolchain.toml`)
- Solana CLI 3.x (Agave) and Anchor CLI 1.2.2 (via `avm`)
- Node.js 24 and npm
- A wallet such as Phantom, set to devnet, with a little devnet SOL for the fees and rent

### Program

```bash
git clone https://github.com/fernando1000/solana-anchor-token-faucet.git
cd solana-anchor-token-faucet
anchor build
cargo test           # runs the LiteSVM tests
```

### Front end

The app is already set up for the faucet on devnet listed above:

```bash
cd app
npm install
npm run dev
```

Open the local URL, connect your wallet on devnet, and claim. The RPC endpoint defaults to `https://api.devnet.solana.com` and can be changed with `VITE_RPC_URL`.

### Deploying your own copy

From the project root, with your own program ID:

```bash
anchor keys sync     # writes your program keypair's address into lib.rs and Anchor.toml
anchor build
solana airdrop 2 --url devnet
anchor deploy        # the cluster is set to devnet in Anchor.toml
```

Then create your faucet and regenerate the client. The script pays with the Solana CLI wallet (`~/.config/solana/id.json`), which becomes the faucet's authority, and writes the new addresses to `app/src/devnet.json`:

```bash
npm install
npx tsx scripts/create-faucet.ts
cd app
npm install
npx codama run js    # regenerates the client from target/idl/token_faucet.json
npm run dev
```

---

Made by Fernando Santos · [YouTube tutorial](https://youtu.be/nwiPYPpMqrs) · [LinkedIn](https://www.linkedin.com/in/fernando-blockchain)
