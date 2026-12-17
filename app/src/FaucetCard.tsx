import { useCallback, useEffect, useState } from "react";
import type { Address } from "@solana/kit";
import { useWalletAccountTransactionSendingSigner } from "@solana/react";
import type { UiWalletAccount } from "@wallet-standard/react";
import { claim, loadFaucet, MINT, toUi } from "./faucet";

type Loaded = Awaited<ReturnType<typeof loadFaucet>>;

const explorer = `https://explorer.solana.com/address/${MINT}?cluster=devnet`;

// The seconds left until `time`, updated every second.
function useCountdown(time: bigint) {
  const [now, setNow] = useState(() => Date.now() / 1000);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now() / 1000), 1000);
    return () => clearInterval(timer);
  }, []);
  return Math.max(0, Math.ceil(Number(time) - now));
}

export function FaucetCard({ account }: { account: UiWalletAccount }) {
  const signer = useWalletAccountTransactionSendingSigner(account, "solana:devnet");
  const owner = account.address as Address;

  const [faucet, setFaucet] = useState<Loaded | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const seconds = useCountdown(faucet?.nextClaimAt ?? 0n);

  const refresh = useCallback(async () => setFaucet(await loadFaucet(owner)), [owner]);

  useEffect(() => {
    refresh().catch((e) => setError(String(e)));
  }, [refresh]);

  async function handleClaim() {
    setBusy(true);
    setError(null);
    try {
      await claim(signer);
      await refresh();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }

  const errorLine = error && <p className="error">{error}</p>;
  if (!faucet) return errorLine || <p className="hint">Loading…</p>;

  const { balance, claimed, limit } = faucet;
  const countdown = `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
  const ready = claimed < limit ? "Ready to claim" : "Nothing left to claim";

  return (
    <section className="card stack">
      <div>
        <h2 className="label">Your balance</h2>
        <p className="balance">{toUi(balance)}</p>
      </div>

      <div className="claim">
        <button className="primary" disabled={busy} onClick={handleClaim}>
          {busy ? "Claiming…" : "Claim"}
        </button>
        <span className="countdown">{seconds > 0 ? `Next claim in ${countdown}` : ready}</span>
      </div>

      <div>
        <div className="limit">
          <span className="label">Claimed</span>
          <span>
            {toUi(claimed)} / {toUi(limit)}
          </span>
        </div>
        <progress max={Number(limit)} value={Number(claimed)} />
      </div>

      {errorLine}

      <a className="mint" href={explorer} target="_blank" rel="noreferrer">
        {MINT}
      </a>
    </section>
  );
}
