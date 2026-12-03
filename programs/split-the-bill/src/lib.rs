use anchor_lang::prelude::*;

declare_id!("EgvBPRj5EKhpJWJ9GkTXpG4oa7PMWFdzAXo3BArHUsD");

#[program]
pub mod split_the_bill {
    use super::*;

    pub fn create_bill(ctx: Context<CreateBill>, roommate_b: Pubkey) -> Result<()> {
        require!(roommate_b != ctx.accounts.payer.key(), SplitError::SameRoommate);
        let bill = &mut ctx.accounts.bill;
        bill.roommate_a = ctx.accounts.payer.key();
        bill.roommate_b = roommate_b;
        bill.bump = ctx.bumps.bill;
        Ok(())
    }

    pub fn log_payment(ctx: Context<LogPayment>, amount: u64) -> Result<()> {
        require!(amount > 0, SplitError::ZeroAmount);
        let bill = &mut ctx.accounts.bill;
        let signer = ctx.accounts.roommate.key();
        if signer == bill.roommate_a {
            bill.paid_a = bill.paid_a.checked_add(amount).ok_or_else(|| error!(SplitError::Overflow))?;
        } else if signer == bill.roommate_b {
            bill.paid_b = bill.paid_b.checked_add(amount).ok_or_else(|| error!(SplitError::Overflow))?;
        } else {
            return err!(SplitError::NotRoommate);
        }
        let a_ahead = bill.paid_a >= bill.paid_b;
        let diff = if a_ahead { bill.paid_a - bill.paid_b } else { bill.paid_b - bill.paid_a };
        bill.amount_owed = diff / 2;
        bill.creditor = if bill.amount_owed == 0 { Pubkey::default() } else if a_ahead { bill.roommate_a } else { bill.roommate_b };
        bill.debtor = if bill.amount_owed == 0 { Pubkey::default() } else if a_ahead { bill.roommate_b } else { bill.roommate_a };
        Ok(())
    }
}

// Stores both roommates, what each paid, and who owes whom (debtor -> creditor).
// Roommate A pays the rent. Either roommate can change it by logging a payment.
#[account]
#[derive(InitSpace)]
pub struct Bill {
    pub roommate_a: Pubkey,
    pub roommate_b: Pubkey,
    pub paid_a: u64,
    pub paid_b: u64,
    pub debtor: Pubkey,
    pub creditor: Pubkey,
    pub amount_owed: u64,
    pub bump: u8,
}

#[derive(Accounts)]
#[instruction(roommate_b: Pubkey)]
pub struct CreateBill<'info> {
    // Ledger of payments and debt. Roommate A pays rent. Only A or B can change it.
    #[account(init, payer = payer, space = 8 + Bill::INIT_SPACE, seeds = [b"bill", payer.key().as_ref(), roommate_b.as_ref()], bump)]
    pub bill: Account<'info, Bill>,
    // Roommate A. Pays the rent and must sign.
    #[account(mut)]
    pub payer: Signer<'info>,
    // Creates the bill account. No rent is paid to it, and nobody changes it.
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct LogPayment<'info> {
    // Same ledger. No extra rent. Only a roommate who signs can change it.
    #[account(mut, seeds = [b"bill", bill.roommate_a.as_ref(), bill.roommate_b.as_ref()], bump = bill.bump)]
    pub bill: Account<'info, Bill>,
    // Roommate logging the payment. Must sign. Does not pay rent.
    pub roommate: Signer<'info>,
}

#[error_code]
pub enum SplitError {
    #[msg("Only a roommate on this bill can log a payment")]
    NotRoommate,
    #[msg("Pick a different second roommate")]
    SameRoommate,
    #[msg("Amount must be greater than zero")]
    ZeroAmount,
    #[msg("Payment does not fit in u64")]
    Overflow,
}
