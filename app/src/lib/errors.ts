import { PROGRAM_ID } from './program';

const PROGRAM_ERRORS: Record<number, string> = {
  6000: 'Only a roommate on this bill can log a payment.',
  6001: 'Pick a different second roommate.',
  6002: 'Amount must be greater than zero.',
  6003: 'Payment does not fit in u64.',
};

function firstMatch(message: string, patterns: RegExp[]): string | null {
  for (const pattern of patterns) {
    const match = pattern.exec(message);
    if (match) return match[0];
  }
  return null;
}

/** Turns an SDK/wallet/runtime error into an actionable message for the UI. */
export function describeError(error: unknown): string {
  const raw = error instanceof Error ? error.message : String(error);

  const customCode = /custom program error(?:\s+code)?[:\s]*0x([0-9a-f]+)/i.exec(raw);
  if (customCode) {
    const code = parseInt(customCode[1]!, 16);
    if (code >= 6000 && code <= 6003) {
      return PROGRAM_ERRORS[code]!;
    }
    return `Program error ${code}: ${raw}`;
  }

  const known = firstMatch(raw, [
    /user rejected[^.]*/i,
    /rejected the request/i,
    /insufficient funds[^.]*/i,
    /insufficient lamports[^.]*/i,
    /blockhash not found/i,
    /blockhash expired/i,
    /already in use/i,
  ]);
  if (known) {
    const lower = known.toLowerCase();
    if (lower.includes('reject')) return 'You rejected the request in your wallet.';
    if (lower.includes('insufficient')) return 'Not enough SOL for fees and rent.';
    if (lower.includes('blockhash')) return 'The transaction expired. Please try again.';
    if (lower.includes('already in use')) return 'A bill already exists for this roommate pair.';
  }

  return raw.length > 240 ? `${raw.slice(0, 240)}…` : raw;
}

export function explorerTxUrl(signature: string): string {
  const base = process.env.NEXT_PUBLIC_SOLANA_EXPLORER ?? 'https://explorer.solana.com';
  return `${base}/tx/${signature}?cluster=devnet`;
}

export function explorerAddressUrl(address: string): string {
  const base = process.env.NEXT_PUBLIC_SOLANA_EXPLORER ?? 'https://explorer.solana.com';
  return `${base}/address/${address}?cluster=devnet`;
}

export { PROGRAM_ID };
