//! Integration tests for the `split_the_bill` program.
//!
//! Every test runs the actual SBF binary in LiteSVM. The program exposes two
//! instructions:
//!   * `create_bill(roommate_b)` - creates the bill PDA (roommate A = payer).
//!   * `log_payment(amount)`     - records a payment by either roommate and
//!                                 recomputes who owes whom (`diff / 2`).

use {
    anchor_lang::{
        prelude::Pubkey,
        solana_program::{
            instruction::{error::InstructionError, Instruction},
            system_program,
        },
        AccountDeserialize, InstructionData, Space, ToAccountMetas,
    },
    litesvm::{
        types::{FailedTransactionMetadata, TransactionMetadata, TransactionResult},
        LiteSVM,
    },
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
    solana_transaction_error::TransactionError,
    split_the_bill::{Bill, SplitError},
};

const AIRDROP_LAMPORTS: u64 = 10_000_000_000;

// ---------------------------------------------------------------------------
// Fixtures and helpers
// ---------------------------------------------------------------------------

struct Ctx {
    svm: LiteSVM,
    payer: Keypair, // roommate A / bill creator
    roommate_b: Keypair,
    stranger: Keypair, // signed, but is not a roommate on the bill
    bill: Pubkey,
}

fn bill_pda(a: &Pubkey, b: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[b"bill", a.as_ref(), b.as_ref()], &split_the_bill::id()).0
}

fn new_ctx() -> Ctx {
    let mut svm = LiteSVM::new();
    let bytes = include_bytes!(concat!(
        env!("CARGO_TARGET_TMPDIR"),
        "/../deploy/split_the_bill.so"
    ));
    svm.add_program(split_the_bill::id(), bytes).unwrap();

    let payer = Keypair::new();
    let roommate_b = Keypair::new();
    let stranger = Keypair::new();
    for key in [&payer, &roommate_b, &stranger] {
        svm.airdrop(&key.pubkey(), AIRDROP_LAMPORTS).unwrap();
    }

    let bill = bill_pda(&payer.pubkey(), &roommate_b.pubkey());
    Ctx {
        svm,
        payer,
        roommate_b,
        stranger,
        bill,
    }
}

fn create_bill_ix(bill: Pubkey, payer: Pubkey, roommate_b: Pubkey) -> Instruction {
    Instruction::new_with_bytes(
        split_the_bill::id(),
        &split_the_bill::instruction::CreateBill { roommate_b }.data(),
        split_the_bill::accounts::CreateBill {
            bill,
            payer,
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    )
}

fn log_payment_ix(bill: Pubkey, roommate: Pubkey, amount: u64) -> Instruction {
    Instruction::new_with_bytes(
        split_the_bill::id(),
        &split_the_bill::instruction::LogPayment { amount }.data(),
        split_the_bill::accounts::LogPayment { bill, roommate }.to_account_metas(None),
    )
}

fn send(
    svm: &mut LiteSVM,
    fee_payer: &Keypair,
    signers: &[&Keypair],
    ixs: &[Instruction],
) -> TransactionResult {
    let blockhash = svm.latest_blockhash();
    let message = Message::new_with_blockhash(ixs, Some(&fee_payer.pubkey()), &blockhash);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(message), signers).unwrap();
    svm.send_transaction(tx)
}

fn assert_ok(result: TransactionResult) -> TransactionMetadata {
    result.unwrap_or_else(|e| panic!("expected success, got {:?}; logs: {:?}", e.err, e.meta.logs))
}

fn assert_failed(result: TransactionResult) -> FailedTransactionMetadata {
    result.expect_err("expected the transaction to fail")
}

/// Assert an exact Anchor error code (6000 + enum variant index).
fn assert_anchor_error(result: TransactionResult, expected: SplitError) {
    let failed = assert_failed(result);
    let expected_code = u32::from(expected);
    match failed.err {
        TransactionError::InstructionError(_, InstructionError::Custom(code)) => {
            assert_eq!(code, expected_code, "logs: {:?}", failed.meta.logs);
        }
        other => panic!(
            "expected Custom({expected_code}), got {other:?}; logs: {:?}",
            failed.meta.logs
        ),
    }
}

fn read_bill(ctx: &Ctx) -> Bill {
    let account = ctx.svm.get_account(&ctx.bill).unwrap();
    let mut data: &[u8] = &account.data;
    Bill::try_deserialize(&mut data).unwrap()
}

fn setup_bill(ctx: &mut Ctx) {
    let ix = create_bill_ix(ctx.bill, ctx.payer.pubkey(), ctx.roommate_b.pubkey());
    assert_ok(send(
        &mut ctx.svm,
        &ctx.payer,
        &[&ctx.payer],
        &[ix],
    ));
}

/// All bill fields, so failed transactions can be checked for no side effects.
fn snapshot(b: &Bill) -> (Pubkey, Pubkey, u64, u64, Pubkey, Pubkey, u64, u8) {
    (
        b.roommate_a,
        b.roommate_b,
        b.paid_a,
        b.paid_b,
        b.debtor,
        b.creditor,
        b.amount_owed,
        b.bump,
    )
}

// ---------------------------------------------------------------------------
// Expected account inputs
// ---------------------------------------------------------------------------

#[test]
fn create_bill_expects_bill_payer_and_system_program_with_correct_flags() {
    let ctx = new_ctx();
    let ix = create_bill_ix(ctx.bill, ctx.payer.pubkey(), ctx.roommate_b.pubkey());

    assert_eq!(ix.accounts.len(), 3);
    assert_eq!(ix.accounts[0].pubkey, ctx.bill);
    assert!(ix.accounts[0].is_writable);
    assert!(!ix.accounts[0].is_signer);
    assert_eq!(ix.accounts[1].pubkey, ctx.payer.pubkey());
    assert!(ix.accounts[1].is_writable);
    assert!(ix.accounts[1].is_signer);
    assert_eq!(ix.accounts[2].pubkey, system_program::ID);
    assert!(!ix.accounts[2].is_writable);
    assert!(!ix.accounts[2].is_signer);
}

#[test]
fn log_payment_expects_writable_bill_and_signing_roommate() {
    let ctx = new_ctx();
    let ix = log_payment_ix(ctx.bill, ctx.roommate_b.pubkey(), 100);

    assert_eq!(ix.accounts.len(), 2);
    assert_eq!(ix.accounts[0].pubkey, ctx.bill);
    assert!(ix.accounts[0].is_writable);
    assert!(!ix.accounts[0].is_signer);
    assert_eq!(ix.accounts[1].pubkey, ctx.roommate_b.pubkey());
    assert!(!ix.accounts[1].is_writable);
    assert!(ix.accounts[1].is_signer);
}

// ---------------------------------------------------------------------------
// create_bill - happy path
// ---------------------------------------------------------------------------

#[test]
fn create_bill_initializes_state_and_charges_payer_rent() {
    let mut ctx = new_ctx();
    let balance_before = ctx.svm.get_account(&ctx.payer.pubkey()).unwrap().lamports;

    let ix = create_bill_ix(ctx.bill, ctx.payer.pubkey(), ctx.roommate_b.pubkey());
    assert_ok(send(&mut ctx.svm, &ctx.payer, &[&ctx.payer], &[ix]));

    let account = ctx.svm.get_account(&ctx.bill).unwrap();
    assert_eq!(account.owner, split_the_bill::id());
    assert_eq!(account.data.len(), 8 + Bill::INIT_SPACE);
    assert!(account.lamports > 0, "bill must hold rent lamports");
    let balance_after = ctx.svm.get_account(&ctx.payer.pubkey()).unwrap().lamports;
    assert!(balance_after < balance_before, "payer must fund the new account");

    let (expected_bill, bump) = Pubkey::find_program_address(
        &[
            b"bill",
            ctx.payer.pubkey().as_ref(),
            ctx.roommate_b.pubkey().as_ref(),
        ],
        &split_the_bill::id(),
    );
    assert_eq!(expected_bill, ctx.bill);

    let bill = read_bill(&ctx);
    assert_eq!(bill.roommate_a, ctx.payer.pubkey());
    assert_eq!(bill.roommate_b, ctx.roommate_b.pubkey());
    assert_eq!(bill.paid_a, 0);
    assert_eq!(bill.paid_b, 0);
    assert_eq!(bill.amount_owed, 0);
    assert_eq!(bill.creditor, Pubkey::default());
    assert_eq!(bill.debtor, Pubkey::default());
    assert_eq!(bill.bump, bump);
}

#[test]
fn create_bill_uses_a_distinct_pda_per_roommate_pair() {
    let mut ctx = new_ctx();
    setup_bill(&mut ctx);

    let other_b = Keypair::new();
    ctx.svm.airdrop(&other_b.pubkey(), AIRDROP_LAMPORTS).unwrap();
    let other_bill = bill_pda(&ctx.payer.pubkey(), &other_b.pubkey());
    assert_ne!(other_bill, ctx.bill);

    let ix = create_bill_ix(other_bill, ctx.payer.pubkey(), other_b.pubkey());
    assert_ok(send(&mut ctx.svm, &ctx.payer, &[&ctx.payer], &[ix]));

    let first = read_bill(&ctx);
    let account = ctx.svm.get_account(&other_bill).unwrap();
    let mut data: &[u8] = &account.data;
    let second = Bill::try_deserialize(&mut data).unwrap();
    assert_eq!(first.roommate_b, ctx.roommate_b.pubkey());
    assert_eq!(second.roommate_a, ctx.payer.pubkey());
    assert_eq!(second.roommate_b, other_b.pubkey());
}

// ---------------------------------------------------------------------------
// create_bill - invalid inputs and unauthorized transactions
// ---------------------------------------------------------------------------

#[test]
fn create_bill_rejects_same_roommate() {
    let mut ctx = new_ctx();
    let self_bill = bill_pda(&ctx.payer.pubkey(), &ctx.payer.pubkey());
    let ix = create_bill_ix(self_bill, ctx.payer.pubkey(), ctx.payer.pubkey());

    assert_anchor_error(
        send(&mut ctx.svm, &ctx.payer, &[&ctx.payer], &[ix]),
        SplitError::SameRoommate,
    );
    assert!(ctx.svm.get_account(&self_bill).is_none());
}

#[test]
fn create_bill_rejects_payer_that_does_not_sign() {
    let mut ctx = new_ctx();
    let relayer = Keypair::new();
    ctx.svm.airdrop(&relayer.pubkey(), AIRDROP_LAMPORTS).unwrap();

    let mut ix = create_bill_ix(ctx.bill, ctx.payer.pubkey(), ctx.roommate_b.pubkey());
    ix.accounts[1].is_signer = false;

    assert_failed(send(&mut ctx.svm, &relayer, &[&relayer], &[ix]));
    assert!(ctx.svm.get_account(&ctx.bill).is_none());
}

#[test]
fn create_bill_rejects_payer_that_is_not_writable() {
    let mut ctx = new_ctx();
    let relayer = Keypair::new();
    ctx.svm.airdrop(&relayer.pubkey(), AIRDROP_LAMPORTS).unwrap();

    let mut ix = create_bill_ix(ctx.bill, ctx.payer.pubkey(), ctx.roommate_b.pubkey());
    ix.accounts[1].is_writable = false;

    assert_failed(send(
        &mut ctx.svm,
        &relayer,
        &[&relayer, &ctx.payer],
        &[ix],
    ));
    assert!(ctx.svm.get_account(&ctx.bill).is_none());
}

#[test]
fn create_bill_rejects_bill_address_that_is_not_the_derived_pda() {
    let mut ctx = new_ctx();
    let wrong_bill = Pubkey::new_unique();
    let ix = create_bill_ix(wrong_bill, ctx.payer.pubkey(), ctx.roommate_b.pubkey());

    assert_failed(send(&mut ctx.svm, &ctx.payer, &[&ctx.payer], &[ix]));
    assert!(ctx.svm.get_account(&wrong_bill).is_none());
    assert!(ctx.svm.get_account(&ctx.bill).is_none());
}

#[test]
fn create_bill_rejects_wrong_system_program() {
    let mut ctx = new_ctx();
    let mut ix = create_bill_ix(ctx.bill, ctx.payer.pubkey(), ctx.roommate_b.pubkey());
    ix.accounts[2].pubkey = Pubkey::new_unique();

    assert_failed(send(&mut ctx.svm, &ctx.payer, &[&ctx.payer], &[ix]));
    assert!(ctx.svm.get_account(&ctx.bill).is_none());
}

#[test]
fn create_bill_rejects_missing_system_program_account() {
    let mut ctx = new_ctx();
    let mut ix = create_bill_ix(ctx.bill, ctx.payer.pubkey(), ctx.roommate_b.pubkey());
    ix.accounts.truncate(2);

    assert_failed(send(&mut ctx.svm, &ctx.payer, &[&ctx.payer], &[ix]));
    assert!(ctx.svm.get_account(&ctx.bill).is_none());
}

#[test]
fn create_bill_rejects_duplicate_initialization() {
    let mut ctx = new_ctx();
    setup_bill(&mut ctx);
    let before = snapshot(&read_bill(&ctx));

    let ix = create_bill_ix(ctx.bill, ctx.payer.pubkey(), ctx.roommate_b.pubkey());
    assert_failed(send(&mut ctx.svm, &ctx.payer, &[&ctx.payer], &[ix]));

    assert_eq!(snapshot(&read_bill(&ctx)), before);
}

// ---------------------------------------------------------------------------
// log_payment - happy path and debt math
// ---------------------------------------------------------------------------

#[test]
fn log_payment_by_roommate_a_makes_roommate_b_the_debtor() {
    let mut ctx = new_ctx();
    setup_bill(&mut ctx);

    let ix = log_payment_ix(ctx.bill, ctx.payer.pubkey(), 100);
    assert_ok(send(&mut ctx.svm, &ctx.payer, &[&ctx.payer], &[ix]));

    let bill = read_bill(&ctx);
    assert_eq!(bill.paid_a, 100);
    assert_eq!(bill.paid_b, 0);
    assert_eq!(bill.amount_owed, 50);
    assert_eq!(bill.creditor, ctx.payer.pubkey());
    assert_eq!(bill.debtor, ctx.roommate_b.pubkey());
}

#[test]
fn log_payment_by_roommate_b_flips_the_debt_direction() {
    let mut ctx = new_ctx();
    setup_bill(&mut ctx);

    let ix = log_payment_ix(ctx.bill, ctx.roommate_b.pubkey(), 100);
    // roommate B signs the payment; A remains the fee payer.
    assert_ok(send(
        &mut ctx.svm,
        &ctx.payer,
        &[&ctx.payer, &ctx.roommate_b],
        &[ix],
    ));

    let bill = read_bill(&ctx);
    assert_eq!(bill.paid_a, 0);
    assert_eq!(bill.paid_b, 100);
    assert_eq!(bill.amount_owed, 50);
    assert_eq!(bill.creditor, ctx.roommate_b.pubkey());
    assert_eq!(bill.debtor, ctx.payer.pubkey());
}

#[test]
fn log_payment_accumulates_and_recomputes_after_each_payment() {
    let mut ctx = new_ctx();
    setup_bill(&mut ctx);

    for amount in [10, 25] {
        let ix = log_payment_ix(ctx.bill, ctx.payer.pubkey(), amount);
        assert_ok(send(&mut ctx.svm, &ctx.payer, &[&ctx.payer], &[ix]));
    }
    let ix = log_payment_ix(ctx.bill, ctx.roommate_b.pubkey(), 5);
    assert_ok(send(
        &mut ctx.svm,
        &ctx.payer,
        &[&ctx.payer, &ctx.roommate_b],
        &[ix],
    ));

    let bill = read_bill(&ctx);
    assert_eq!(bill.paid_a, 35);
    assert_eq!(bill.paid_b, 5);
    assert_eq!(bill.amount_owed, 15); // (35 - 5) / 2
    assert_eq!(bill.creditor, ctx.payer.pubkey());
    assert_eq!(bill.debtor, ctx.roommate_b.pubkey());

    // A larger payment by B flips the direction.
    let ix = log_payment_ix(ctx.bill, ctx.roommate_b.pubkey(), 40);
    assert_ok(send(
        &mut ctx.svm,
        &ctx.payer,
        &[&ctx.payer, &ctx.roommate_b],
        &[ix],
    ));

    let bill = read_bill(&ctx);
    assert_eq!(bill.paid_a, 35);
    assert_eq!(bill.paid_b, 45);
    assert_eq!(bill.amount_owed, 5); // (45 - 35) / 2
    assert_eq!(bill.creditor, ctx.roommate_b.pubkey());
    assert_eq!(bill.debtor, ctx.payer.pubkey());
}

#[test]
fn log_payment_with_equal_totals_clears_the_debt() {
    let mut ctx = new_ctx();
    setup_bill(&mut ctx);

    let payer_key = ctx.payer.pubkey();
    let roommate_b_key = ctx.roommate_b.pubkey();
    for roommate in [payer_key, roommate_b_key] {
        let ix = log_payment_ix(ctx.bill, roommate, 100);
        let signers: &[&Keypair] = if roommate == payer_key {
            &[&ctx.payer]
        } else {
            &[&ctx.payer, &ctx.roommate_b]
        };
        assert_ok(send(&mut ctx.svm, &ctx.payer, signers, &[ix]));
    }

    let bill = read_bill(&ctx);
    assert_eq!(bill.paid_a, 100);
    assert_eq!(bill.paid_b, 100);
    assert_eq!(bill.amount_owed, 0);
    assert_eq!(bill.creditor, Pubkey::default());
    assert_eq!(bill.debtor, Pubkey::default());
}

// ---------------------------------------------------------------------------
// log_payment - edge cases
// ---------------------------------------------------------------------------

#[test]
fn log_payment_rounds_odd_differences_down() {
    let mut ctx = new_ctx();
    setup_bill(&mut ctx);

    let ix = log_payment_ix(ctx.bill, ctx.payer.pubkey(), 101);
    assert_ok(send(&mut ctx.svm, &ctx.payer, &[&ctx.payer], &[ix]));
    let ix = log_payment_ix(ctx.bill, ctx.roommate_b.pubkey(), 100);
    assert_ok(send(
        &mut ctx.svm,
        &ctx.payer,
        &[&ctx.payer, &ctx.roommate_b],
        &[ix],
    ));

    let bill = read_bill(&ctx);
    assert_eq!(bill.amount_owed, 0); // 1 / 2 == 0
    assert_eq!(bill.creditor, Pubkey::default());
    assert_eq!(bill.debtor, Pubkey::default());

    // A difference of 2 yields an owed amount of 1 and restores the direction.
    let ix = log_payment_ix(ctx.bill, ctx.payer.pubkey(), 1);
    assert_ok(send(&mut ctx.svm, &ctx.payer, &[&ctx.payer], &[ix]));
    let bill = read_bill(&ctx);
    assert_eq!(bill.paid_a, 102);
    assert_eq!(bill.paid_b, 100);
    assert_eq!(bill.amount_owed, 1); // 2 / 2 == 1
    assert_eq!(bill.creditor, ctx.payer.pubkey());
    assert_eq!(bill.debtor, ctx.roommate_b.pubkey());
}

#[test]
fn log_payment_of_one_lamport_rounds_to_zero_owed() {
    let mut ctx = new_ctx();
    setup_bill(&mut ctx);

    let ix = log_payment_ix(ctx.bill, ctx.payer.pubkey(), 1);
    assert_ok(send(&mut ctx.svm, &ctx.payer, &[&ctx.payer], &[ix]));

    let bill = read_bill(&ctx);
    assert_eq!(bill.paid_a, 1);
    assert_eq!(bill.amount_owed, 0);
    assert_eq!(bill.creditor, Pubkey::default());
    assert_eq!(bill.debtor, Pubkey::default());
}

#[test]
fn log_payment_rejects_amount_that_overflows_the_running_total() {
    let mut ctx = new_ctx();
    setup_bill(&mut ctx);

    let ix = log_payment_ix(ctx.bill, ctx.payer.pubkey(), u64::MAX);
    assert_ok(send(&mut ctx.svm, &ctx.payer, &[&ctx.payer], &[ix]));
    let before = snapshot(&read_bill(&ctx));

    let ix = log_payment_ix(ctx.bill, ctx.payer.pubkey(), 1);
    assert_anchor_error(
        send(&mut ctx.svm, &ctx.payer, &[&ctx.payer], &[ix]),
        SplitError::Overflow,
    );
    assert_eq!(snapshot(&read_bill(&ctx)), before, "failed tx must roll back");
}

#[test]
fn log_payment_rejects_overflow_for_roommate_b_too() {
    let mut ctx = new_ctx();
    setup_bill(&mut ctx);

    let ix = log_payment_ix(ctx.bill, ctx.roommate_b.pubkey(), u64::MAX);
    assert_ok(send(
        &mut ctx.svm,
        &ctx.payer,
        &[&ctx.payer, &ctx.roommate_b],
        &[ix],
    ));
    let before = snapshot(&read_bill(&ctx));

    let ix = log_payment_ix(ctx.bill, ctx.roommate_b.pubkey(), 1);
    assert_anchor_error(
        send(
            &mut ctx.svm,
            &ctx.payer,
            &[&ctx.payer, &ctx.roommate_b],
            &[ix],
        ),
        SplitError::Overflow,
    );
    assert_eq!(snapshot(&read_bill(&ctx)), before);
}

// ---------------------------------------------------------------------------
// log_payment - invalid inputs and unauthorized transactions
// ---------------------------------------------------------------------------

#[test]
fn log_payment_rejects_zero_amount() {
    let mut ctx = new_ctx();
    setup_bill(&mut ctx);
    let before = snapshot(&read_bill(&ctx));

    let ix = log_payment_ix(ctx.bill, ctx.payer.pubkey(), 0);
    assert_anchor_error(
        send(&mut ctx.svm, &ctx.payer, &[&ctx.payer], &[ix]),
        SplitError::ZeroAmount,
    );
    assert_eq!(snapshot(&read_bill(&ctx)), before);
}

#[test]
fn log_payment_rejects_signer_that_is_not_a_roommate() {
    let mut ctx = new_ctx();
    setup_bill(&mut ctx);
    let before = snapshot(&read_bill(&ctx));

    let ix = log_payment_ix(ctx.bill, ctx.stranger.pubkey(), 100);
    assert_anchor_error(
        send(&mut ctx.svm, &ctx.stranger, &[&ctx.stranger], &[ix]),
        SplitError::NotRoommate,
    );
    assert_eq!(snapshot(&read_bill(&ctx)), before);
}

#[test]
fn log_payment_rejects_roommate_that_does_not_sign() {
    let mut ctx = new_ctx();
    setup_bill(&mut ctx);
    let before = snapshot(&read_bill(&ctx));

    let mut ix = log_payment_ix(ctx.bill, ctx.roommate_b.pubkey(), 100);
    ix.accounts[1].is_signer = false;

    assert_failed(send(&mut ctx.svm, &ctx.payer, &[&ctx.payer], &[ix]));
    assert_eq!(snapshot(&read_bill(&ctx)), before);
}

#[test]
fn log_payment_rejects_bill_that_is_not_writable() {
    let mut ctx = new_ctx();
    setup_bill(&mut ctx);
    let before = snapshot(&read_bill(&ctx));

    let mut ix = log_payment_ix(ctx.bill, ctx.payer.pubkey(), 100);
    ix.accounts[0].is_writable = false;

    assert_failed(send(&mut ctx.svm, &ctx.payer, &[&ctx.payer], &[ix]));
    assert_eq!(snapshot(&read_bill(&ctx)), before);
}

#[test]
fn log_payment_rejects_unknown_bill_account() {
    let mut ctx = new_ctx();
    setup_bill(&mut ctx);
    let before = snapshot(&read_bill(&ctx));

    let ix = log_payment_ix(Pubkey::new_unique(), ctx.payer.pubkey(), 100);
    assert_failed(send(&mut ctx.svm, &ctx.payer, &[&ctx.payer], &[ix]));
    assert_eq!(snapshot(&read_bill(&ctx)), before);
}

#[test]
fn log_payment_rejects_missing_roommate_account() {
    let mut ctx = new_ctx();
    setup_bill(&mut ctx);
    let before = snapshot(&read_bill(&ctx));

    let mut ix = log_payment_ix(ctx.bill, ctx.payer.pubkey(), 100);
    ix.accounts.truncate(1);

    assert_failed(send(&mut ctx.svm, &ctx.payer, &[&ctx.payer], &[ix]));
    assert_eq!(snapshot(&read_bill(&ctx)), before);
}

#[test]
fn program_rejects_unknown_instruction_discriminator() {
    let mut ctx = new_ctx();
    let ix = Instruction::new_with_bytes(
        split_the_bill::id(),
        &[0u8; 8],
        split_the_bill::accounts::CreateBill {
            bill: ctx.bill,
            payer: ctx.payer.pubkey(),
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    );

    assert_failed(send(&mut ctx.svm, &ctx.payer, &[&ctx.payer], &[ix]));
    assert!(ctx.svm.get_account(&ctx.bill).is_none());
}
