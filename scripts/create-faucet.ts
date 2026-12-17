import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import {
  AccountRole,
  address,
  appendTransactionMessageInstruction,
  assertIsTransactionWithBlockhashLifetime,
  createKeyPairSignerFromBytes,
  createSolanaRpc,
  createSolanaRpcSubscriptions,
  createTransactionMessage,
  getAddressEncoder,
  getI64Encoder,
  getProgramDerivedAddress,
  getU64Encoder,
  pipe,
  sendAndConfirmTransactionFactory,
  setTransactionMessageFeePayerSigner,
  setTransactionMessageLifetimeUsingBlockhash,
  signTransactionMessageWithSigners,
} from "@solana/kit";
import { SYSTEM_PROGRAM_ADDRESS } from "@solana-program/system";
import { TOKEN_PROGRAM_ADDRESS } from "@solana-program/token";

const RPC_URL = process.env.RPC_URL ?? "https://api.devnet.solana.com";
const WS_URL = process.env.WS_URL ?? "wss://api.devnet.solana.com";
const rpc = createSolanaRpc(RPC_URL);
const rpcSubscriptions = createSolanaRpcSubscriptions(WS_URL);

// The same rules as the test, in base units: one token is 10^6.
const AMOUNT = 100_000_000n;
const COOLDOWN = 60n;
const MAX_PER_WALLET = 300_000_000n;

// The wallet that deployed the program creates the faucet.
const secret = JSON.parse(readFileSync(`${homedir()}/.config/solana/id.json`, "utf8"));
const authority = await createKeyPairSignerFromBytes(new Uint8Array(secret));

// Same seeds as the program.
const idl = JSON.parse(readFileSync("target/idl/token_faucet.json", "utf8"));
const programAddress = address(idl.address);
const addressEncoder = getAddressEncoder();
const [faucet] = await getProgramDerivedAddress({
  programAddress,
  seeds: ["faucet", addressEncoder.encode(authority.address)],
});
const [mint] = await getProgramDerivedAddress({
  programAddress,
  seeds: ["mint", addressEncoder.encode(faucet)],
});

const { discriminator } = idl.instructions.find(
  (instruction: { name: string }) => instruction.name === "create_faucet",
);
const createFaucet = {
  programAddress,
  accounts: [
    { address: authority.address, role: AccountRole.WRITABLE_SIGNER, signer: authority },
    { address: faucet, role: AccountRole.WRITABLE },
    { address: mint, role: AccountRole.WRITABLE },
    { address: TOKEN_PROGRAM_ADDRESS, role: AccountRole.READONLY },
    { address: SYSTEM_PROGRAM_ADDRESS, role: AccountRole.READONLY },
  ],
  data: new Uint8Array([
    ...discriminator,
    ...getU64Encoder().encode(AMOUNT),
    ...getI64Encoder().encode(COOLDOWN),
    ...getU64Encoder().encode(MAX_PER_WALLET),
  ]),
};

const { value: blockhash } = await rpc.getLatestBlockhash().send();
const message = pipe(
  createTransactionMessage({ version: 0 }),
  (m) => setTransactionMessageFeePayerSigner(authority, m),
  (m) => setTransactionMessageLifetimeUsingBlockhash(blockhash, m),
  (m) => appendTransactionMessageInstruction(createFaucet, m),
);
const transaction = await signTransactionMessageWithSigners(message);
assertIsTransactionWithBlockhashLifetime(transaction);
const sendAndConfirm = sendAndConfirmTransactionFactory({ rpc, rpcSubscriptions });
await sendAndConfirm(transaction, { commitment: "confirmed" });

// The front end reads these addresses.
mkdirSync("app/src", { recursive: true });
writeFileSync("app/src/devnet.json", JSON.stringify({ faucet, mint }, null, 2) + "\n");

console.log(`Faucet: ${faucet}`);
console.log(`Mint:   ${mint}`);
