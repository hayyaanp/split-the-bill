'use client';

import {
  WalletReadyGate,
  useConnect,
  useConnectedWallet,
  useDisconnect,
  useWallets,
} from '@solana/kit-plugin-wallet/react';
import type { AppClient } from '@/app/providers';
import { explorerAddressUrl } from '@/lib/errors';
import { shortAddress } from '@/lib/format';
import { useMounted } from '@/lib/useMounted';

function WalletControls({ client }: { client: AppClient }) {
  const wallets = useWallets(client);
  const connected = useConnectedWallet(client);
  const { dispatch: connect, isRunning } = useConnect(client);
  const { dispatch: disconnect } = useDisconnect(client);

  if (connected) {
    return (
      <div className="wallet-pill">
        <span className="wallet-dot" aria-hidden="true" />
        <a
          className="wallet-address"
          href={explorerAddressUrl(connected.account.address)}
          target="_blank"
          rel="noreferrer"
          title={connected.account.address}
        >
          {shortAddress(connected.account.address)}
        </a>
        <button className="button ghost small" onClick={() => disconnect()}>
          Disconnect
        </button>
      </div>
    );
  }

  if (wallets.length === 0) {
    return (
      <div className="wallet-empty">
        <span className="muted">No Solana wallet detected.</span>
        <a href="https://phantom.app/download" target="_blank" rel="noreferrer">
          Get a wallet ↗
        </a>
      </div>
    );
  }

  return (
    <div className="wallet-list">
      {wallets.map((wallet, index) => (
        <button
          key={`${wallet.name}-${index}`}
          className="button primary small"
          disabled={isRunning}
          onClick={() => connect(wallet)}
        >
          {isRunning ? 'Connecting…' : `Connect ${wallet.name}`}
        </button>
      ))}
    </div>
  );
}

export function WalletButton({ client }: { client: AppClient }) {
  const mounted = useMounted();

  // The server cannot know which wallets the browser has, so render a stable
  // placeholder until hydration finishes.
  if (!mounted) {
    return <span className="wallet-placeholder" aria-hidden="true" />;
  }

  return (
    <WalletReadyGate client={client} fallback={<span className="muted">Checking wallets…</span>}>
      <WalletControls client={client} />
    </WalletReadyGate>
  );
}
