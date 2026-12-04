'use client';

import { useEffect, type FormEvent } from 'react';
import type { Address } from '@solana/kit';
import { useSendTransaction } from '@solana/react';
import type { AppClient } from '@/app/providers';
import { describeError, explorerTxUrl } from '@/lib/errors';
import { getCreateBillInstruction } from '@/lib/program';

type Props = {
  client: AppClient;
  payer: Address;
  roommateBInput: string;
  onRoommateBInput: (value: string) => void;
  roommateB: Address | null;
  isSelf: boolean;
  canSend: boolean;
  onSuccess: () => void;
};

export function CreateBillCard({
  client,
  payer,
  roommateBInput,
  onRoommateBInput,
  roommateB,
  isSelf,
  canSend,
  onSuccess,
}: Props) {
  const { dispatch, isRunning, error, data } = useSendTransaction(client);
  const signature = data?.context.signature;

  useEffect(() => {
    if (signature) onSuccess();
  }, [signature, onSuccess]);

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!roommateB || isSelf || !canSend || isRunning) return;
    const instruction = await getCreateBillInstruction({ payer, roommateB });
    dispatch([instruction]);
  };

  const invalidAddress = roommateBInput.trim().length > 0 && !roommateB;
  const disabled = !roommateB || invalidAddress || isSelf || !canSend || isRunning;

  return (
    <section className="card">
      <div className="card-head">
        <div>
          <span className="step-label">Step 1</span>
          <h2>Open a bill</h2>
          <p className="card-sub">You&apos;ll be roommate A. Add your roommate&apos;s address.</p>
        </div>
      </div>

      <form className="stack" onSubmit={submit}>
        <div className="field">
          <label htmlFor="roommate-b">Roommate&apos;s wallet address</label>
          <input
            id="roommate-b"
            value={roommateBInput}
            onChange={(event) => onRoommateBInput(event.target.value)}
            placeholder="e.g. 7xKX…"
            spellCheck={false}
            autoComplete="off"
            aria-invalid={invalidAddress || isSelf}
          />
          <p className="field-hint">Both of you share one ledger account for this pair of wallets.</p>
        </div>

        {invalidAddress && <p className="hint error">Enter a valid Solana address.</p>}
        {isSelf && <p className="hint error">Pick a different roommate than your own wallet.</p>}
        {!canSend && (
          <p className="hint error">Your wallet must support transaction v1 to sign.</p>
        )}

        <button className="button primary" type="submit" disabled={disabled}>
          {isRunning ? 'Opening bill…' : 'Open bill'}
        </button>
      </form>

      {error != null && (
        <p className="hint error" role="alert">
          {describeError(error)}
        </p>
      )}
      {signature && (
        <p className="hint success" role="status">
          Bill created.{' '}
          <a href={explorerTxUrl(signature)} target="_blank" rel="noreferrer">
            View transaction ↗
          </a>
        </p>
      )}
    </section>
  );
}
