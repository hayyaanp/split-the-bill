'use client';

import { createClient, lamports } from '@solana/kit';
import { solanaRpc } from '@solana/kit-plugin-rpc';
import { walletSigner } from '@solana/kit-plugin-wallet';
import { ClientProvider } from '@solana/react';

const rpcUrl = process.env.NEXT_PUBLIC_SOLANA_RPC_URL ?? 'https://api.devnet.solana.com';
const rpcSubscriptionsUrl = process.env.NEXT_PUBLIC_SOLANA_WS_URL ?? 'wss://api.devnet.solana.com';

// One wallet-backed client for the whole app. The connected wallet fills both
// payer and identity roles; transactions are v1 (resource limits in the message).
export const client = createClient()
  .use(walletSigner({ chain: 'solana:devnet' }))
  .use(
    solanaRpc({
      rpcUrl,
      rpcSubscriptionsUrl,
      transactionConfig: { version: 1, priorityFeeLamports: lamports(5_000n) },
    }),
  );

export type AppClient = Awaited<typeof client>;

export function Providers({ children }: { children: React.ReactNode }) {
  return <ClientProvider client={client}>{children}</ClientProvider>;
}
