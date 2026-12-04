import { sol, solToLamports } from '@solana/kit';

const LAMPORTS_PER_SOL = 1_000_000_000n;

/**
 * Formats lamports as SOL with at least two and at most nine decimals.
 *
 * Integer math keeps the output identical on the server and the client — an
 * `Intl.NumberFormat` with the system locale could otherwise disagree.
 */
export function formatSol(value: bigint): string {
  const negative = value < 0n;
  const abs = negative ? -value : value;
  const whole = abs / LAMPORTS_PER_SOL;
  const fraction = (abs % LAMPORTS_PER_SOL).toString().padStart(9, '0').replace(/0+$/, '');
  const decimals = fraction.length < 2 ? fraction.padEnd(2, '0') : fraction;
  return `${negative ? '-' : ''}${whole}.${decimals}`;
}

/** Parses a decimal SOL string into lamports, or null when it is invalid. */
export function parseSolAmount(input: string): bigint | null {
  const trimmed = input.trim().replace(',', '.');
  if (!trimmed) return null;
  try {
    const lamports = solToLamports(sol(trimmed));
    return lamports >= 0n ? lamports : null;
  } catch {
    return null;
  }
}

export function shortAddress(value: string): string {
  return value.length > 12 ? `${value.slice(0, 4)}…${value.slice(-4)}` : value;
}
