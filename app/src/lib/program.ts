import {
  AccountRole,
  address,
  fetchEncodedAccount,
  getAddressDecoder,
  getAddressEncoder,
  getProgramDerivedAddress,
  getU64Codec,
  type Address,
  type Instruction,
  type ReadonlyUint8Array,
} from '@solana/kit';

/** Deployed program address (see Anchor.toml). */
export const PROGRAM_ID = address('EgvBPRj5EKhpJWJ9GkTXpG4oa7PMWFdzAXo3BArHUsD');
export const SYSTEM_PROGRAM_ID = address('11111111111111111111111111111111');

// Discriminators and account layout come from target/idl/split_the_bill.json.
const CREATE_BILL_DISCRIMINATOR = new Uint8Array([28, 241, 180, 161, 109, 255, 220, 44]);
const LOG_PAYMENT_DISCRIMINATOR = new Uint8Array([232, 135, 193, 22, 233, 8, 79, 234]);
const BILL_DISCRIMINATOR = new Uint8Array([70, 76, 251, 175, 212, 227, 212, 179]);
const BILL_ACCOUNT_SIZE = 161; // 8-byte discriminator + 153 bytes of Bill

const addressEncoder = getAddressEncoder();
const addressDecoder = getAddressDecoder();
const u64Codec = getU64Codec();

export type BillState = {
  roommateA: Address;
  roommateB: Address;
  paidA: bigint;
  paidB: bigint;
  debtor: Address;
  creditor: Address;
  amountOwed: bigint;
  bump: number;
};

function concatBytes(...chunks: ReadonlyUint8Array[]): Uint8Array {
  const total = chunks.reduce((sum, chunk) => sum + chunk.length, 0);
  const result = new Uint8Array(total);
  let offset = 0;
  for (const chunk of chunks) {
    result.set(chunk, offset);
    offset += chunk.length;
  }
  return result;
}

function hasPrefix(data: ReadonlyUint8Array, prefix: Uint8Array): boolean {
  if (data.length < prefix.length) return false;
  for (let index = 0; index < prefix.length; index += 1) {
    if (data[index] !== prefix[index]) return false;
  }
  return true;
}

/** Derives the `bill` PDA: seeds = ["bill", roommateA, roommateB]. */
export async function deriveBillAddress(roommateA: Address, roommateB: Address): Promise<Address> {
  const [bill] = await getProgramDerivedAddress({
    programAddress: PROGRAM_ID,
    seeds: [new TextEncoder().encode('bill'), addressEncoder.encode(roommateA), addressEncoder.encode(roommateB)],
  });
  return bill;
}

export async function getCreateBillInstruction({
  payer,
  roommateB,
}: {
  payer: Address;
  roommateB: Address;
}): Promise<Instruction> {
  const bill = await deriveBillAddress(payer, roommateB);
  return {
    programAddress: PROGRAM_ID,
    accounts: [
      { address: bill, role: AccountRole.WRITABLE },
      { address: payer, role: AccountRole.WRITABLE_SIGNER },
      { address: SYSTEM_PROGRAM_ID, role: AccountRole.READONLY },
    ],
    data: concatBytes(CREATE_BILL_DISCRIMINATOR, addressEncoder.encode(roommateB)),
  };
}

export async function getLogPaymentInstruction({
  roommateA,
  roommateB,
  roommate,
  amountLamports,
}: {
  roommateA: Address;
  roommateB: Address;
  roommate: Address;
  amountLamports: bigint;
}): Promise<Instruction> {
  const bill = await deriveBillAddress(roommateA, roommateB);
  return {
    programAddress: PROGRAM_ID,
    accounts: [
      { address: bill, role: AccountRole.WRITABLE },
      { address: roommate, role: AccountRole.READONLY_SIGNER },
    ],
    data: concatBytes(LOG_PAYMENT_DISCRIMINATOR, u64Codec.encode(amountLamports)),
  };
}

/** Decodes a Bill account after checking its discriminator and owner upstream. */
export function decodeBill(data: ReadonlyUint8Array): BillState {
  if (data.length !== BILL_ACCOUNT_SIZE || !hasPrefix(data, BILL_DISCRIMINATOR)) {
    throw new Error('This account is not a valid Bill account.');
  }
  return {
    roommateA: addressDecoder.decode(data.slice(8, 40)),
    roommateB: addressDecoder.decode(data.slice(40, 72)),
    paidA: u64Codec.decode(data.slice(72, 80)),
    paidB: u64Codec.decode(data.slice(80, 88)),
    debtor: addressDecoder.decode(data.slice(88, 120)),
    creditor: addressDecoder.decode(data.slice(120, 152)),
    amountOwed: u64Codec.decode(data.slice(152, 160)),
    bump: data[160]!,
  };
}

type FetchEncodedAccount = typeof fetchEncodedAccount;
type Rpc = Parameters<FetchEncodedAccount>[0];

/**
 * Fetches and decodes the bill for two roommates. The PDA seeds are ordered
 * (roommate A, roommate B), so both orderings are checked: the connected wallet
 * may be either side of an existing bill. `state` is null if neither exists.
 */
export async function fetchBill(
  rpc: Rpc,
  connected: Address,
  other: Address,
): Promise<{ bill: Address; state: BillState | null }> {
  const preferred = await deriveBillAddress(connected, other);
  const reverse = await deriveBillAddress(other, connected);

  for (const candidate of [preferred, reverse]) {
    const account = await fetchEncodedAccount(rpc, candidate);
    if (!account.exists) continue;
    if (account.programAddress !== PROGRAM_ID) {
      throw new Error('The bill PDA is not owned by the Split the Bill program.');
    }
    return { bill: candidate, state: decodeBill(account.data) };
  }
  return { bill: preferred, state: null };
}
