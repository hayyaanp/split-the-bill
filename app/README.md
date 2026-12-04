# Split the Bill dapp

A Next.js App Router frontend for the `split_the_bill` Anchor program. It uses a
Kit plugin client (`@solana/kit` + `@solana/kit-plugin-rpc` +
`@solana/kit-plugin-wallet`) with Wallet Standard discovery and `@solana/react`
bindings. Target cluster: **devnet**.

## Features

- Connect any Wallet Standard wallet (no wallet-adapter packages).
- Create a bill by entering your roommate's address; you are roommate A.
- Look up an existing bill from either side — both PDA seed orderings are tried.
- See each roommate's paid totals and who owes whom (the program splits the
  difference with `diff / 2`, so odd differences round down).
- Log payments in SOL; the connected wallet signs as the roommate making the
  payment.
- Transaction status, explorer links, and mapped program/wallet errors.

## Run locally

```bash
cd app
npm install
cp .env.example .env.local   # optional: override the devnet endpoints
npm run dev
```

Open http://localhost:3000. The program is already deployed at the address in
`Anchor.toml`, so no local validator is needed.

Other commands:

```bash
npm run typecheck
npm run build      # static export -> out/
npm run preview    # serve the exported out/ directory
```

## Deploy

The dapp is entirely client-side, so it is built as a static export
(`output: 'export'` in `next.config.ts`). `npm run build` writes `out/`; there is
no Next.js server in production.

Netlify settings are committed in the repo-root `netlify.toml`:

- base directory: `app`
- build command: `npm run build`
- publish directory: `out`
- `NETLIFY_NEXT_PLUGIN_SKIP=true` so Netlify serves the static export directly
  instead of running its Next.js runtime

`next start` is not used. To preview the production output locally, run
`npm run preview`.

## How the client talks to the program

`src/lib/program.ts` contains hand-written typed instruction builders and the
Bill account decoder. Instruction discriminators, the account layout, and PDAs
are taken from `target/idl/split_the_bill.json` (regenerate with `anchor build`
after changing the Rust program). If the program is redeployed to a new address,
update `PROGRAM_ID` there and the cluster address in `Anchor.toml`.

Transactions are v1 (`transactionConfig: { version: 1 }`). The UI checks
`connected.supportedTransactionVersions.has(1)` before enabling writes; wallets
that cannot sign v1 get an upgrade prompt instead of a failing signature
request.

## Notes

- Devnet only — balances shown are devnet SOL.
- Bill accounts store lamports as plain `u64` values; the UI presents them in
  SOL using Kit's fixed-point helpers rather than float division.
- The account fetched from RPC is validated by PDA derivation, program owner,
  discriminator, and exact size before decoding.
