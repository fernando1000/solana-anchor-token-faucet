use {
    anchor_lang::{
        prelude::{Clock, Pubkey},
        solana_program::instruction::Instruction,
        system_program, AccountDeserialize, InstructionData, ToAccountMetas,
    },
    anchor_spl::{
        associated_token,
        token::{self, spl_token::instruction::mint_to, Mint, TokenAccount},
    },
    litesvm::{types::TransactionResult, LiteSVM},
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
    token_faucet::{accounts, instruction, Faucet, CLAIM_SEED, FAUCET_SEED, MINT_SEED},
};

const ONE_SOL: u64 = 1_000_000_000;

// With 6 decimals, one token is 10^6 base units.
fn tokens(amount: u64) -> u64 {
    amount * 10u64.pow(6)
}

// A fresh runtime with our program loaded, and two funded wallets:
// Alice, who creates the faucet, and Bob, who claims from it.
fn setup() -> (LiteSVM, Keypair, Keypair) {
    let mut svm = LiteSVM::new();
    let program = include_bytes!(concat!(
        env!("CARGO_TARGET_TMPDIR"),
        "/../deploy/token_faucet.so"
    ));
    svm.add_program(token_faucet::id(), program).unwrap();
    let alice = Keypair::new();
    let bob = Keypair::new();
    svm.airdrop(&alice.pubkey(), 10 * ONE_SOL).unwrap();
    svm.airdrop(&bob.pubkey(), 10 * ONE_SOL).unwrap();
    (svm, alice, bob)
}

// Same seeds as the program.
fn faucet_pda(authority: &Pubkey) -> Pubkey {
    let seeds: &[&[u8]] = &[FAUCET_SEED, authority.as_ref()];
    Pubkey::find_program_address(seeds, &token_faucet::id()).0
}

fn mint_pda(faucet: &Pubkey) -> Pubkey {
    let seeds: &[&[u8]] = &[MINT_SEED, faucet.as_ref()];
    Pubkey::find_program_address(seeds, &token_faucet::id()).0
}

fn claim_pda(faucet: &Pubkey, claimer: &Pubkey) -> Pubkey {
    let seeds: &[&[u8]] = &[CLAIM_SEED, faucet.as_ref(), claimer.as_ref()];
    Pubkey::find_program_address(seeds, &token_faucet::id()).0
}

fn ata(owner: &Pubkey, mint: &Pubkey) -> Pubkey {
    associated_token::get_associated_token_address(owner, mint)
}

// LiteSVM lets us overwrite the Clock sysvar: jump into the future without waiting.
fn move_clock_forward(svm: &mut LiteSVM, seconds: i64) {
    let mut clock = svm.get_sysvar::<Clock>();
    clock.unix_timestamp += seconds;
    svm.set_sysvar(&clock);
}

fn send(svm: &mut LiteSVM, signer: &Keypair, ix: Instruction) -> TransactionResult {
    svm.expire_blockhash();
    let blockhash = svm.latest_blockhash();
    let msg = Message::new_with_blockhash(&[ix], Some(&signer.pubkey()), &blockhash);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[signer]).unwrap();
    svm.send_transaction(tx)
}

// Calls our program.
fn call(
    svm: &mut LiteSVM,
    signer: &Keypair,
    data: impl InstructionData,
    accounts: impl ToAccountMetas,
) -> TransactionResult {
    let metas = accounts.to_account_metas(None);
    let ix = Instruction::new_with_bytes(token_faucet::id(), &data.data(), metas);
    send(svm, signer, ix)
}

fn create_faucet(
    svm: &mut LiteSVM,
    authority: &Keypair,
    amount: u64,
    cooldown: i64,
    max_per_wallet: u64,
) -> TransactionResult {
    let faucet = faucet_pda(&authority.pubkey());
    let accounts = accounts::CreateFaucet {
        authority: authority.pubkey(),
        faucet,
        mint: mint_pda(&faucet),
        token_program: token::ID,
        system_program: system_program::ID,
    };
    let data = instruction::CreateFaucet {
        amount,
        cooldown,
        max_per_wallet,
    };
    call(svm, authority, data, accounts)
}

fn claim_accounts(claimer: &Pubkey, faucet: &Pubkey) -> accounts::Claim {
    let mint = mint_pda(faucet);
    accounts::Claim {
        claimer: *claimer,
        faucet: *faucet,
        mint,
        claim_record: claim_pda(faucet, claimer),
        claimer_ata: ata(claimer, &mint),
        token_program: token::ID,
        associated_token_program: associated_token::ID,
        system_program: system_program::ID,
    }
}

fn claim(svm: &mut LiteSVM, claimer: &Keypair, faucet: &Pubkey) -> TransactionResult {
    let accounts = claim_accounts(&claimer.pubkey(), faucet);
    call(svm, claimer, instruction::Claim {}, accounts)
}

fn update_faucet(
    svm: &mut LiteSVM,
    authority: &Keypair,
    faucet: &Pubkey,
    amount: u64,
    cooldown: i64,
    max_per_wallet: u64,
) -> TransactionResult {
    let accounts = accounts::UpdateFaucet {
        authority: authority.pubkey(),
        faucet: *faucet,
    };
    let data = instruction::UpdateFaucet {
        amount,
        cooldown,
        max_per_wallet,
    };
    call(svm, authority, data, accounts)
}

fn fetch<T: AccountDeserialize>(svm: &LiteSVM, address: &Pubkey) -> T {
    let account = svm.get_account(address).unwrap();
    T::try_deserialize(&mut account.data.as_slice()).unwrap()
}

// How many tokens a wallet holds.
fn balance(svm: &LiteSVM, owner: &Pubkey, mint: &Pubkey) -> u64 {
    fetch::<TokenAccount>(svm, &ata(owner, mint)).amount
}

// On failure, shows the program logs.
#[track_caller]
fn assert_ok(result: TransactionResult) {
    if let Err(failed) = result {
        panic!("{}\n{}", failed.err, failed.meta.logs.join("\n"));
    }
}

// The transaction must fail, with this text in the program logs.
#[track_caller]
fn assert_fails(result: TransactionResult, text: &str) {
    let logs = result.unwrap_err().meta.logs.join("\n");
    assert!(logs.contains(text), "expected {text:?}\n{logs}");
}

#[test]
fn claims_follow_the_rules() {
    let (mut svm, alice, bob) = setup();
    let faucet = faucet_pda(&alice.pubkey());
    let mint = mint_pda(&faucet);
    create_faucet(&mut svm, &alice, tokens(100), 60, tokens(300)).unwrap();
    let state: Mint = fetch(&svm, &mint);
    assert_eq!(state.mint_authority, Some(faucet).into());

    assert_ok(claim(&mut svm, &bob, &faucet));
    assert_eq!(balance(&svm, &bob.pubkey(), &mint), tokens(100));
    assert_fails(claim(&mut svm, &bob, &faucet), "TooSoon");

    move_clock_forward(&mut svm, 59);
    assert_fails(claim(&mut svm, &bob, &faucet), "TooSoon");
    move_clock_forward(&mut svm, 1);
    assert_ok(claim(&mut svm, &bob, &faucet));
    assert_eq!(balance(&svm, &bob.pubkey(), &mint), tokens(200));

    move_clock_forward(&mut svm, 60);
    assert_ok(claim(&mut svm, &bob, &faucet));
    assert_eq!(balance(&svm, &bob.pubkey(), &mint), tokens(300));
    move_clock_forward(&mut svm, 60);
    assert_fails(claim(&mut svm, &bob, &faucet), "LimitReached");

    assert_ok(claim(&mut svm, &alice, &faucet));
    assert_eq!(balance(&svm, &alice.pubkey(), &mint), tokens(100));
    assert_eq!(fetch::<Mint>(&svm, &mint).supply, tokens(400));
}

#[test]
fn bob_cannot_use_alices_record() {
    let (mut svm, alice, bob) = setup();
    let faucet = faucet_pda(&alice.pubkey());
    let mint = mint_pda(&faucet);
    create_faucet(&mut svm, &alice, tokens(100), 60, tokens(100)).unwrap();
    assert_ok(claim(&mut svm, &alice, &faucet));
    assert_ok(claim(&mut svm, &bob, &faucet));
    move_clock_forward(&mut svm, 60);
    assert_fails(claim(&mut svm, &bob, &faucet), "LimitReached");

    let accounts = accounts::Claim {
        claim_record: claim_pda(&faucet, &alice.pubkey()),
        ..claim_accounts(&bob.pubkey(), &faucet)
    };
    let result = call(&mut svm, &bob, instruction::Claim {}, accounts);

    assert_fails(result, "ConstraintSeeds");
    assert_eq!(balance(&svm, &bob.pubkey(), &mint), tokens(100));
}

#[test]
fn bob_cannot_update_alices_faucet() {
    let (mut svm, alice, bob) = setup();
    let faucet = faucet_pda(&alice.pubkey());
    create_faucet(&mut svm, &alice, tokens(100), 60, tokens(300)).unwrap();

    let result = update_faucet(&mut svm, &bob, &faucet, tokens(100), 60, tokens(900));

    assert_fails(result, "ConstraintSeeds");
    assert_eq!(fetch::<Faucet>(&svm, &faucet).max_per_wallet, tokens(300));
}

#[test]
fn limit_below_one_claim_fails() {
    let (mut svm, alice, _) = setup();

    let result = create_faucet(&mut svm, &alice, tokens(100), 60, tokens(99));

    assert_fails(result, "InvalidRules");
    assert!(svm.get_account(&faucet_pda(&alice.pubkey())).is_none());
}

#[test]
fn alice_cannot_mint_directly() {
    let (mut svm, alice, _) = setup();
    let faucet = faucet_pda(&alice.pubkey());
    let mint = mint_pda(&faucet);
    create_faucet(&mut svm, &alice, tokens(100), 60, tokens(300)).unwrap();
    assert_ok(claim(&mut svm, &alice, &faucet));

    let to = ata(&alice.pubkey(), &mint);
    let ix = mint_to(&token::ID, &mint, &to, &alice.pubkey(), &[], tokens(1_000)).unwrap();
    let result = send(&mut svm, &alice, ix);

    assert_fails(result, "owner does not match");
    assert_eq!(fetch::<Mint>(&svm, &mint).supply, tokens(100));
}
