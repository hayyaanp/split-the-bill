use {
    anchor_lang::{
        prelude::Pubkey,
        solana_program::{instruction::Instruction, system_program},
        AccountDeserialize, InstructionData, ToAccountMetas,
    },
    litesvm::LiteSVM,
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
};

#[test]
fn test_create_bill_and_log_payment() {
    let program_id = split_the_bill::id();
    let payer = Keypair::new();
    let roommate_b = Keypair::new();
    let (bill, _bump) = Pubkey::find_program_address(
        &[
            b"bill",
            payer.pubkey().as_ref(),
            roommate_b.pubkey().as_ref(),
        ],
        &program_id,
    );
    let mut svm = LiteSVM::new();
    let bytes = include_bytes!(concat!(
        env!("CARGO_TARGET_TMPDIR"),
        "/../deploy/split_the_bill.so"
    ));
    svm.add_program(program_id, bytes).unwrap();
    svm.airdrop(&payer.pubkey(), 1_000_000_000).unwrap();

    let instruction = Instruction::new_with_bytes(
        program_id,
        &split_the_bill::instruction::CreateBill {
            roommate_b: roommate_b.pubkey(),
        }
        .data(),
        split_the_bill::accounts::CreateBill {
            bill,
            payer: payer.pubkey(),
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    );

    let blockhash = svm.latest_blockhash();
    let msg = Message::new_with_blockhash(&[instruction], Some(&payer.pubkey()), &blockhash);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[&payer]).unwrap();

    let res = svm.send_transaction(tx);
    assert!(res.is_ok());

    let bill_account = svm.get_account(&bill).unwrap();
    let mut data: &[u8] = &bill_account.data;
    let bill_state = split_the_bill::Bill::try_deserialize(&mut data).unwrap();
    assert_eq!(bill_state.roommate_a, payer.pubkey());
    assert_eq!(bill_state.roommate_b, roommate_b.pubkey());
    assert_eq!(bill_state.paid_a, 0);

    let instruction = Instruction::new_with_bytes(
        program_id,
        &split_the_bill::instruction::LogPayment { amount: 100 }.data(),
        split_the_bill::accounts::LogPayment {
            bill,
            roommate: payer.pubkey(),
        }
        .to_account_metas(None),
    );

    let blockhash = svm.latest_blockhash();
    let msg = Message::new_with_blockhash(&[instruction], Some(&payer.pubkey()), &blockhash);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[&payer]).unwrap();

    let res = svm.send_transaction(tx);
    assert!(res.is_ok());

    let bill_account = svm.get_account(&bill).unwrap();
    let mut data: &[u8] = &bill_account.data;
    let bill_state = split_the_bill::Bill::try_deserialize(&mut data).unwrap();
    assert_eq!(bill_state.paid_a, 100);
    assert_eq!(bill_state.amount_owed, 50);
    assert_eq!(bill_state.creditor, payer.pubkey());
    assert_eq!(bill_state.debtor, roommate_b.pubkey());
}
