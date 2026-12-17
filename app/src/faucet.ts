import {
  address,
  appendTransactionMessageInstruction,
  compileTransaction,
  createSolanaRpc,
  createTransactionMessage,
  getBase58Decoder,
  getBase64EncodedWireTransaction,
  pipe,
  setTransactionMessageFeePayerSigner,
  setTransactionMessageLifetimeUsingBlockhash,
  signAndSendTransactionMessageWithSigners,
  type Address,
  type Instruction,
  type Signature,
  type TransactionSendingSigner,
} from "@solana/kit";
import {
  fetchMaybeToken,
  findAssociatedTokenPda,
  TOKEN_PROGRAM_ADDRESS,
} from "@solana-program/token";
import devnet from "./devnet.json";
import {
  fetchFaucet,
  fetchMaybeClaimRecord,
  findClaimRecordPda,
  getClaimInstructionAsync,
} from "./generated";

export const FAUCET = address(devnet.faucet);
export const MINT = address(devnet.mint);

export const RPC_URL = import.meta.env.VITE_RPC_URL ?? "https://api.devnet.solana.com";
export const rpc = createSolanaRpc(RPC_URL);

// Builds a transaction with one instruction and simulates it first: if a program
// would reject it, the wallet never opens. Then the wallet signs and sends it,
// and we wait until the network confirms it.
async function send(signer: TransactionSendingSigner, instruction: Instruction) {
  const { value: blockhash } = await rpc.getLatestBlockhash().send();
  const message = pipe(
    createTransactionMessage({ version: 0 }),
    (m) => setTransactionMessageFeePayerSigner(signer, m),
    (m) => setTransactionMessageLifetimeUsingBlockhash(blockhash, m),
    (m) => appendTransactionMessageInstruction(instruction, m),
  );
  const unsigned = getBase64EncodedWireTransaction(compileTransaction(message));
  const { value: simulation } = await rpc
    .simulateTransaction(unsigned, { encoding: "base64", sigVerify: false })
    .send();
  if (simulation.err) throw new Error(errorMessage(simulation.logs));
  const signature = getBase58Decoder().decode(
    await signAndSendTransactionMessageWithSigners(message),
  ) as Signature;
  for (let i = 0; i < 60; i++) {
    const { value } = await rpc.getSignatureStatuses([signature]).send();
    if (value[0]?.err) throw new Error(JSON.stringify(value[0].err));
    if (value[0]?.confirmationStatus === "confirmed") return signature;
    if (value[0]?.confirmationStatus === "finalized") return signature;
    await new Promise((resolve) => setTimeout(resolve, 500));
  }
  throw new Error(`Transaction not confirmed: ${signature}`);
}

// Our program logs "Error Message: Too soon: wait for the cooldown to end.",
// and the Token Program logs "Error: insufficient funds".
function errorMessage(logs: readonly string[] | null) {
  const anchor = logs?.find((log) => log.includes("Error Message: "));
  if (anchor) return anchor.split("Error Message: ")[1].replace(/\.$/, "");
  const token = logs?.find((log) => log.startsWith("Program log: Error: "));
  if (token) return token.replace("Program log: Error: ", "").replace(/^./, (c) => c.toUpperCase());
  return "Transaction failed";
}

// How many tokens this wallet holds. A new wallet has no token account yet.
async function loadBalance(owner: Address) {
  const tokenProgram = TOKEN_PROGRAM_ADDRESS;
  const [ata] = await findAssociatedTokenPda({ owner, mint: MINT, tokenProgram });
  const account = await fetchMaybeToken(rpc, ata);
  return account.exists ? account.data.amount : 0n;
}

// Base units to text: with 6 decimals, 1500000 is "1.5".
export function toUi(amount: bigint) {
  return String(Number(amount) / 10 ** 6);
}

export async function loadFaucet(wallet: Address) {
  const { data: rules } = await fetchFaucet(rpc, FAUCET);
  const [recordAddress] = await findClaimRecordPda({ faucet: FAUCET, claimer: wallet });
  const record = await fetchMaybeClaimRecord(rpc, recordAddress);

  return {
    balance: await loadBalance(wallet),
    claimed: record.exists ? record.data.totalClaimed : 0n,
    limit: rules.maxPerWallet,
    nextClaimAt: record.exists ? record.data.lastClaim + rules.cooldown : 0n,
  };
}

export async function claim(wallet: TransactionSendingSigner) {
  const instruction = await getClaimInstructionAsync({
    claimer: wallet,
    faucet: FAUCET,
    mint: MINT,
  });
  return send(wallet, instruction);
}
