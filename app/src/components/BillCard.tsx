'use client';

import { useEffect, useRef, useState, type FormEvent } from 'react';
import type { Address } from '@solana/kit';
import { useSendTransaction } from '@solana/react';
import type { AppClient } from '@/app/providers';
import { describeError, explorerAddressUrl, explorerTxUrl } from '@/lib/errors';
import { formatSol, parseSolAmount, shortAddress } from '@/lib/format';
import { getLogPaymentInstruction, type BillState } from '@/lib/program';

type Props = {
  client: AppClient;
  connected: Address;
  other: Address | null;
  bill: Address | null;
  state: BillState | null;
  isLoading: boolean;
  loadError: unknown;
  canSend: boolean;
  onRefresh: () => void;
};

function ReceiptIcon() {
  return (
    <svg viewBox="0 0 24 24" width="26" height="26" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M6 3h12a1 1 0 0 1 1 1v17l-3-2-2 2-2-2-2 2-2-2-3 2V4a1 1 0 0 1 1-1Z" />
      <path d="M9 8h6M9 12h6" />
    </svg>
  );
}

function CheckIcon() {
  return (
    <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="m5 13 4 4L19 6" />
    </svg>
  );
}

function Skeleton() {
  return (
    <div className="skeleton-stack" aria-label="Loading bill">
      <span className="skeleton skeleton-line w-40" />
      <div className="stats">
        <span className="skeleton skeleton-tile" />
        <span className="skeleton skeleton-tile" />
      </div>
      <span className="skeleton skeleton-band" />
      <span className="skeleton skeleton-line w-100" />
    </div>
  );
}

export function BillCard({
  client,
  connected,
  other,
  bill,
  state,
  isLoading,
  loadError,
  canSend,
  onRefresh,
}: Props) {
  const [amountInput, setAmountInput] = useState('');
  const { dispatch, isRunning, error, data } = useSendTransaction(client);
  const signature = data?.context.signature;
  const handledSignature = useRef<string | null>(null);

  useEffect(() => {
    if (!signature || handledSignature.current === signature) return;
    handledSignature.current = signature;
    setAmountInput('');
    onRefresh();
  }, [signature, onRefresh]);

  const amountLamports = parseSolAmount(amountInput);
  const amountIsValid = amountLamports !== null && amountLamports > 0n;

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!state || !canSend || isRunning || !amountIsValid) return;
    const instruction = await getLogPaymentInstruction({
      roommateA: state.roommateA,
      roommateB: state.roommateB,
      roommate: connected,
      amountLamports: amountLamports!,
    });
    dispatch([instruction]);
  };

  const youAreA = state ? connected === state.roommateA : true;
  const yourPaid = state ? (youAreA ? state.paidA : state.paidB) : 0n;
  const theirPaid = state ? (youAreA ? state.paidB : state.paidA) : 0n;
  const settled = !state || state.amountOwed === 0n;
  const youOwe = Boolean(state && !settled && state.debtor === connected);

  return (
    <section className="card">
      <div className="card-head">
        <div>
          <span className="step-label">Step 2</span>
          <h2>Shared ledger</h2>
          <p className="card-sub">
            {other ? `With ${shortAddress(other)}` : 'Add a roommate address to load a bill.'}
          </p>
        </div>
        {bill && (
          <button className="button ghost small" onClick={onRefresh} disabled={isLoading}>
            {isLoading ? 'Refreshing…' : 'Refresh'}
          </button>
        )}
      </div>

      {loadError ? (
        <div className="state-block">
          <p className="hint error" role="alert">{describeError(loadError)}</p>
          <button className="button ghost small" onClick={onRefresh}>
            Try again
          </button>
        </div>
      ) : isLoading && !state ? (
        <Skeleton />
      ) : !state ? (
        <div className="state-block empty">
          <span className="empty-icon"><ReceiptIcon /></span>
          <strong>No bill yet</strong>
          <p className="muted">
            Open a bill on the left, then log who paid what. Both roommates share the same ledger.
          </p>
        </div>
      ) : (
        <>
          {bill && (
            <p className="bill-address">
              Bill account{' '}
              <a href={explorerAddressUrl(bill)} target="_blank" rel="noreferrer" title={bill}>
                {shortAddress(bill)} ↗
              </a>
            </p>
          )}

          <div className="stats">
            <div className="stat">
              <span className="stat-who">
                <span className="avatar you">{youAreA ? 'A' : 'B'}</span>
                You
              </span>
              <strong>
                {formatSol(yourPaid)} <span className="unit">SOL</span>
              </strong>
            </div>
            <div className="stat">
              <span className="stat-who">
                <span className="avatar them">{youAreA ? 'B' : 'A'}</span>
                Roommate
              </span>
              <strong>
                {formatSol(theirPaid)} <span className="unit">SOL</span>
              </strong>
            </div>
          </div>

          <div className={`settlement ${settled ? 'settled' : 'owing'}`}>
            <span className="settlement-icon">{settled ? <CheckIcon /> : '⇄'}</span>
            <div className="settlement-body">
              {settled ? (
                <>
                  <span className="settlement-title">All settled up</span>
                  <span className="settlement-sub">Nobody owes anything right now.</span>
                </>
              ) : (
                <>
                  <span className="settlement-title">
                    {youOwe ? 'You owe' : 'Owed to you'}
                  </span>
                  <span className="settlement-amount">{formatSol(state.amountOwed)} SOL</span>
                  <span className="settlement-sub">
                    {youOwe
                      ? `to ${shortAddress(state.creditor)}`
                      : `from ${shortAddress(state.debtor)}`}
                  </span>
                </>
              )}
            </div>
          </div>

          <form className="stack" onSubmit={submit}>
            <div className="field">
              <label htmlFor="amount">Amount you paid (SOL)</label>
              <input
                id="amount"
                value={amountInput}
                onChange={(event) => setAmountInput(event.target.value)}
                placeholder="0.00"
                inputMode="decimal"
                autoComplete="off"
              />
              <p className="field-hint">
                Added to your total — the difference between the two totals is split in half.
              </p>
            </div>

            {amountInput.trim().length > 0 && !amountIsValid && (
              <p className="hint error">Enter an amount greater than zero.</p>
            )}
            {!canSend && (
              <p className="hint error">Your wallet must support transaction v1 to sign.</p>
            )}

            <button
              className="button primary"
              type="submit"
              disabled={!canSend || isRunning || !amountIsValid}
            >
              {isRunning ? 'Logging payment…' : 'Log payment'}
            </button>
          </form>

          {error != null && (
            <p className="hint error" role="alert">
              {describeError(error)}
            </p>
          )}
          {signature && (
            <p className="hint success" role="status">
              Payment logged.{' '}
              <a href={explorerTxUrl(signature)} target="_blank" rel="noreferrer">
                View transaction ↗
              </a>
            </p>
          )}
        </>
      )}
    </section>
  );
}
