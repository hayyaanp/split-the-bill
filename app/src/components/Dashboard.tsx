'use client';

import { useCallback, useState } from 'react';
import { address, isAddress, type Address } from '@solana/kit';
import { useConnectedWallet } from '@solana/kit-plugin-wallet/react';
import { useClient, useRequest } from '@solana/react';
import type { AppClient } from '@/app/providers';
import { PROGRAM_ID } from '@/lib/errors';
import { shortAddress } from '@/lib/format';
import { fetchBill } from '@/lib/program';
import { useMounted } from '@/lib/useMounted';
import { BillCard } from './BillCard';
import { CreateBillCard } from './CreateBillCard';
import { WalletButton } from './WalletButton';

export function Dashboard() {
  const client = useClient<AppClient>();
  const mounted = useMounted();
  const connected = useConnectedWallet(client);

  // Only trust wallet state after mount: the server snapshot is always empty,
  // and reading browser state during hydration would mismatch the SSR HTML.
  const walletAddress = mounted ? (connected?.account.address ?? null) : null;
  const connectedAddress: Address | null =
    walletAddress && isAddress(walletAddress) ? address(walletAddress) : null;
  const canSendV1 = mounted && (connected?.supportedTransactionVersions.has(1) ?? false);

  const [roommateBInput, setRoommateBInput] = useState('');
  const trimmedInput = roommateBInput.trim();
  const roommateB: Address | null = isAddress(trimmedInput) ? address(trimmedInput) : null;
  const isSelf = Boolean(roommateB && connectedAddress && roommateB === connectedAddress);

  const billSource = useCallback(async () => {
    if (!connectedAddress || !roommateB) {
      throw new Error('Connect a wallet and enter a valid roommate address.');
    }
    return fetchBill(client.rpc, connectedAddress, roommateB);
  }, [client.rpc, connectedAddress, roommateB]);

  const request = useRequest(connectedAddress && roommateB && !isSelf ? billSource : null);
  const refreshBill = useCallback(() => {
    request.refresh();
  }, [request.refresh]);

  const showBill = Boolean(connectedAddress && roommateB && !isSelf);

  return (
    <main className="shell">
      <header className="topbar">
        <div className="brand">
          <span className="brand-mark" aria-hidden="true">
            <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
              <path d="M4 7h13l-3-3" />
              <path d="M20 17H7l3 3" />
            </svg>
          </span>
          <div className="brand-text">
            <h1>Split the Bill</h1>
            <p>Shared expenses, settled on Solana.</p>
          </div>
        </div>
        <WalletButton client={client} />
      </header>

      {!connectedAddress ? (
        <section className="hero">
          <div className="hero-copy">
            <span className="eyebrow">Devnet preview</span>
            <h2>Shared bills, without the awkward math.</h2>
            <p className="lede">
              Connect a wallet, open a bill with your roommate, and log who paid what. The program
              keeps a running tally and tells you exactly who owes whom.
            </p>
            <ol className="steps">
              <li>
                <span className="step-num">1</span>
                <div>
                  <strong>Connect a wallet</strong>
                  <span className="muted">Any Wallet Standard wallet works.</span>
                </div>
              </li>
              <li>
                <span className="step-num">2</span>
                <div>
                  <strong>Open a bill</strong>
                  <span className="muted">Add your roommate&apos;s address.</span>
                </div>
              </li>
              <li>
                <span className="step-num">3</span>
                <div>
                  <strong>Log payments</strong>
                  <span className="muted">See the difference settle itself.</span>
                </div>
              </li>
            </ol>
            <p className="note">Devnet only — no real SOL is used.</p>
          </div>

          <div className="hero-preview" aria-hidden="true">
            <div className="preview-head">
              <div>
                <span className="preview-label">Apartment 4B</span>
                <span className="preview-sub">Shared ledger</span>
              </div>
              <span className="pill">Live</span>
            </div>
            <div className="preview-rows">
              <div className="preview-row">
                <span>You paid</span>
                <strong>1.20 SOL</strong>
              </div>
              <div className="preview-row">
                <span>Alex paid</span>
                <strong>0.80 SOL</strong>
              </div>
            </div>
            <div className="preview-settle">
              <span className="wallet-dot" />
              <span>
                Alex owes you <strong>0.20 SOL</strong>
              </span>
            </div>
          </div>
        </section>
      ) : (
        <>
          {!canSendV1 && (
            <div className="banner" role="status">
              This wallet does not report support for transaction v1. Update your wallet to create
              bills and log payments.
            </div>
          )}

          <div className="grid">
            <CreateBillCard
              client={client}
              payer={connectedAddress}
              roommateBInput={roommateBInput}
              onRoommateBInput={setRoommateBInput}
              roommateB={roommateB}
              isSelf={isSelf}
              canSend={canSendV1}
              onSuccess={refreshBill}
            />
            <BillCard
              client={client}
              connected={connectedAddress}
              other={roommateB}
              bill={showBill ? (request.data?.bill ?? null) : null}
              state={showBill ? (request.data?.state ?? null) : null}
              isLoading={request.status === 'fetching'}
              loadError={showBill ? request.error : null}
              canSend={canSendV1}
              onRefresh={refreshBill}
            />
          </div>

          <footer className="footer">
            Program <span className="mono" title={PROGRAM_ID}>{shortAddress(PROGRAM_ID)}</span>
            <span className="footer-dot" aria-hidden="true">·</span>
            devnet
          </footer>
        </>
      )}
    </main>
  );
}
