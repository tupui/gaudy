// The campaign's contracts on testnet, with the real registry: what the
// server does once a sale lands, run by hand. Every key is a throwaway
// friendbot account, and the NFT contract is a fresh deployment with a supply
// of 8, so a run is independent of the last.
// - A C sale: the placeholder stands at the address, holds its token, and
//   its word's name points at it among the registry's contracts, where the
//   Stellar CLI looks. Only the payer can upgrade it.
// - A G sale: the wallet signs the name's consent for the vanity account
//   before it exists; the name lands once the account is the wallet's.
// - A G sale whose consent came late: the token, then the name.
// - An upgrade in place, with new art, between two sales: the tokens and
//   their words stay, and the contract sells on.
// - A taken word: the address is still delivered, without a token.
// - A squatted name: the token, without the name, which stays the squatter's.
//   An account of that name takes nothing from a contract.
// - A prefix on the names. A word that cannot be a name: the token alone.
// - Tokens never move. The supply runs out.
//
//   make nft-smoke      (builds the contracts first)

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import {
  Address,
  BASE_FEE,
  Keypair,
  Networks,
  Operation,
  StrKey,
  TransactionBuilder,
  authorizeEntry,
  hash,
  nativeToScVal,
  rpc,
  scValToNative,
  xdr,
} from '@stellar/stellar-sdk';

const RPC = 'https://soroban-testnet.stellar.org';
const PASSPHRASE = Networks.TESTNET;
/** The registry's root on testnet, which knows `unverified`. */
const ROOT_REGISTRY = 'CAAXJETKPYAATU4HVVQUTE2FFBULNFGZNEOC3MS635U5K3GZLAY2HI4M';
const SUPPLY = 8;
const wasm = (name: string) => readFileSync(join(import.meta.dir, `../contracts/target/wasm32v1-none/release/${name}.wasm`));

const server = new rpc.Server(RPC);

function check(ok: unknown, what: string) {
  if (!ok) throw new Error(`FAILED: ${what}`);
  console.log(`✓ ${what}`);
}

async function funded() {
  const keys = Keypair.random();
  const response = await fetch(`https://friendbot.stellar.org?addr=${keys.publicKey()}`);
  if (!response.ok) throw new Error(`friendbot would not fund ${keys.publicKey()}`);
  return keys;
}

async function send(tx: any, signers: Keypair[]) {
  for (const s of signers) tx.sign(s);
  const sent = await server.sendTransaction(tx);
  if (sent.status === 'ERROR') throw new Error(`refused: ${sent.errorResult?.result().switch().name}`);
  for (;;) {
    const got = await server.getTransaction(sent.hash);
    if (got.status === 'SUCCESS') return got;
    if (got.status === 'FAILED') throw new Error(`failed: ${sent.hash}`);
    await Bun.sleep(1000);
  }
}

const builder = async (source: Keypair) =>
  new TransactionBuilder(await server.getAccount(source.publicKey()), { fee: BASE_FEE, networkPassphrase: PASSPHRASE }).setTimeout(60);

/**
 * Calls `method` as `source`, who signs as the transaction's source. Like the
 * server, it hands the network only `source`'s authorization: whatever else
 * a call asks for must come in `auth`, or is refused, as on chain.
 */
async function invoke(source: Keypair, contract: string, method: string, args: xdr.ScVal[], auth?: xdr.SorobanAuthorizationEntry[]) {
  const op = (auth: xdr.SorobanAuthorizationEntry[]) => Operation.invokeContractFunction({ contract, function: method, args, auth });
  if (!auth) {
    const recorded = await server.simulateTransaction((await builder(source)).addOperation(op([])).build());
    if (rpc.Api.isSimulationError(recorded)) throw new Error(recorded.error);
    auth = (recorded.result?.auth ?? []).filter(
      (entry) => entry.credentials.type === 'sorobanCredentialsSourceAccount',
    );
  }
  const tx = await server.prepareTransaction((await builder(source)).addOperation(op(auth)).build());
  const got = await send(tx, [source]);
  return got.returnValue ? scValToNative(got.returnValue) : undefined;
}

/** What `method` answers, read by simulation. */
async function read(contract: string, method: string, args: xdr.ScVal[] = []) {
  const tx = (await builder(operator)).addOperation(Operation.invokeContractFunction({ contract, function: method, args })).build();
  const sim = await server.simulateTransaction(tx);
  if (rpc.Api.isSimulationError(sim)) throw new Error(sim.error);
  return scValToNative(sim.result!.retval);
}

/** The contract error number a call fails with, or 'nothing'. */
async function refusal(act: Promise<unknown>) {
  try {
    await act;
    return 'nothing';
  } catch (error: any) {
    return error.message.match(/Error\(Contract, #(\d+)\)/)?.[1] ?? error.message.match(/Error\((\w+), (\w+)\)/)?.[0] ?? error.message;
  }
}

const str = (s: string) => nativeToScVal(s, { type: 'string' });
const u32 = (n: number) => nativeToScVal(n, { type: 'u32' });
const addr = (a: string) => Address.fromString(a).toScVal();
const bytes = (b: Uint8Array) => xdr.ScVal.scvBytes(Buffer.from(b));
const random32 = () => crypto.getRandomValues(new Uint8Array(32));

/** The contract `deployer` puts at `salt`. */
function deploysAt(deployer: string, salt: Uint8Array) {
  const preimage = xdr.HashIdPreimage.envelopeTypeContractId(
    new xdr.HashIdPreimageContractId({
      networkId: hash(Buffer.from(PASSPHRASE)),
      contractIdPreimage: xdr.ContractIdPreimage.contractIdPreimageFromAddress(
        new xdr.ContractIdPreimageFromAddress({ address: Address.fromString(deployer).toScAddress(), salt: Buffer.from(salt) }),
      ),
    }),
  );
  return StrKey.encodeContract(hash(preimage.toXDR()));
}

/** `len` characters of `address` from a letter, so that the word can be a registry name. */
function wordIn(address: string, len: number) {
  for (;;) {
    const at = 1 + Math.floor(Math.random() * (address.length - len - 1));
    if (/[A-Z]/.test(address[at])) return address.slice(at, at + len);
  }
}

// The cast: Gaudy's admin and operator, a buyer's wallet, a squatter.
const [admin, operator, wallet, squatter] = await Promise.all([funded(), funded(), funded(), funded()]);
console.log(`operator ${operator.publicKey()}, wallet ${wallet.publicKey()}`);
const registry: string = await read(ROOT_REGISTRY, 'fetch_contract_id', [str('unverified')]);
console.log(`registry unverified/ at ${registry}`);

// The contracts, deployed fresh.
async function upload(code: Buffer) {
  const tx = await server.prepareTransaction((await builder(admin)).addOperation(Operation.uploadContractWasm({ wasm: code })).build());
  return scValToNative((await send(tx, [admin])).returnValue!) as Buffer;
}
const placeholderHash = await upload(wasm('gaudy_placeholder'));
const nftHash = await upload(wasm('gaudy_nft'));
const deployed = await server.prepareTransaction(
  (await builder(admin))
    .addOperation(
      Operation.createCustomContract({
        address: Address.fromString(admin.publicKey()),
        wasmHash: nftHash,
        salt: Buffer.from(random32()),
        constructorArgs: [
          addr(admin.publicKey()),
          nativeToScVal([Address.fromString(operator.publicKey())]),
          u32(SUPPLY),
          str('GAUDY'),
          str('GAUDY'),
          bytes(placeholderHash),
          addr(registry),
          str(''),
          str('https://ipfs.filebase.io/ipfs/'),
        ],
      }),
    )
    .build(),
);
const nft = Address.fromScVal((await send(deployed, [admin])).returnValue!).toString();
console.log(`NFT contract ${nft}`);
await invoke(admin, nft, 'set_manifest', [bytes(random32())]);

let prefix = '';
const name = (word: string) => prefix + word.toLowerCase();
/** Who holds the word's name among the registry's contracts, or its accounts. */
const contractOf = (word: string) => read(registry, 'fetch_contract_id', [str(name(word))]).catch(() => null);
const accountOf = (word: string) => read(registry, 'fetch_account_id', [str(name(word))]).catch(() => null);

/** The operator puts the placeholder at a fresh address for the wallet; returns it. */
async function deployC(salt: Uint8Array) {
  const at = deploysAt(nft, salt);
  await invoke(operator, nft, 'deploy', [addr(operator.publicKey()), bytes(salt), addr(wallet.publicKey()), addr(at)]);
  return at;
}

const CID = 'bafkreigi6zxiwbmsbygs5dutkojs25bw4yknfmtbxppjt7xz7le3bbkifu';
const mint = (to: string, word: string, level = 3, tier = 1, cid = CID) =>
  invoke(operator, nft, 'mint', [
    addr(operator.publicKey()),
    addr(to),
    str(word),
    u32(level),
    u32(tier),
    bytes(random32()),
    bytes(random32()),
    str(cid),
  ]);

// A C sale.
const cSalt = random32();
const cAddress = deploysAt(nft, cSalt);
const cWord = wordIn(cAddress, 8);
check((await deployC(cSalt)) === cAddress, `C ${cAddress}: the placeholder stands at the address sold`);
check(Address.fromString(await read(cAddress, 'admin')).toString() === wallet.publicKey(), 'the payer is its admin');
const cToken = await mint(cAddress, cWord, 4, 2);
const cHeld = await read(nft, 'token', [u32(cToken)]);
check(cHeld.owner === cAddress && cHeld.crew === 1 && cHeld.level === 4 && cHeld.tier === 2, `token ${cToken} is on the address, a Bottom Feeder, with what it earned`);
check(cHeld.named && (await contractOf(cWord)) === cAddress, `the contract name ${name(cWord)} points at it in unverified/`);
check((await accountOf(cWord)) === null, 'no account is named after it');
check((await read(registry, 'fetch_contract_owner', [str(name(cWord))])) === nft, 'the NFT contract owns the name, no key');
check((await read(nft, 'token_uri', [u32(cToken)])) === `https://ipfs.filebase.io/ipfs/${CID}`, 'token_uri is the metadata on IPFS, through the gateway');
await invoke(admin, nft, 'set_uri_base', [str('ipfs://')]);
check((await read(nft, 'token_uri', [u32(cToken)])) === `ipfs://${CID}`, 'the admin moves every token behind ipfs://, their ids unchanged');

const upgrade = (who: Keypair) => invoke(who, cAddress, 'upgrade', [bytes(placeholderHash)]);
check((await refusal(upgrade(squatter))) !== 'nothing', 'a stranger cannot upgrade the placeholder');
await upgrade(wallet);
check(true, 'the payer upgrades it');

// A G sale. At BUY NOW the wallet signs the name's consent for an account
// that does not exist yet: an authorization needs no sequence number.
const vanity = Keypair.random();
const gWord = wordIn(vanity.publicKey(), 8);
const latest = (await server.getLatestLedger()).sequence;

/** The wallet's consent that `account` be named after `word`, owned by the NFT contract. */
async function consent(account: string, word: string) {
  const nonce = BigInt.asIntN(64, BigInt('0x' + Buffer.from(random32().slice(0, 8)).toString('hex')));
  const entry = new xdr.SorobanAuthorizationEntry({
    credentials: xdr.SorobanCredentials.sorobanCredentialsAddress(
      new xdr.SorobanAddressCredentials({
        address: Address.fromString(account).toScAddress(),
        nonce,
        signatureExpirationLedger: 0,
        signature: xdr.ScVal.scvVoid(),
      }),
    ),
    rootInvocation: new xdr.SorobanAuthorizedInvocation({
      function: xdr.SorobanAuthorizedFunction.sorobanAuthorizedFunctionTypeContractFn(
        new xdr.InvokeContractArgs({
          contractAddress: Address.fromString(registry).toScAddress(),
          functionName: 'preauthorize_account',
          args: [str(name(word)), addr(account), addr(nft)],
        }),
      ),
      subInvocations: [],
    }),
  });
  return authorizeEntry(entry, wallet, (await server.getLatestLedger()).sequence + 100_000, PASSPHRASE);
}
const sendConsent = async (account: string, word: string, signed: xdr.SorobanAuthorizationEntry) =>
  invoke(operator, registry, 'preauthorize_account', [str(name(word)), addr(account), addr(nft)], [signed]);
const signed = await consent(vanity.publicKey(), gWord);

/** The sale's handover: the account, with the wallet its only signer. */
async function handover(keys: Keypair) {
  const tx = (await builder(wallet))
    .addOperation(Operation.createAccount({ destination: keys.publicKey(), startingBalance: '2' }))
    .addOperation(
      Operation.setOptions({
        source: keys.publicKey(),
        masterWeight: 0,
        lowThreshold: 1,
        medThreshold: 1,
        highThreshold: 1,
        signer: { ed25519PublicKey: wallet.publicKey(), weight: 1 },
      }),
    )
    .build();
  await send(tx, [wallet, keys]);
}
await handover(vanity);
await sendConsent(vanity.publicKey(), gWord, signed);
check(true, `G ${vanity.publicKey()}: the server sends the consent the wallet signed for it`);
const gToken = await mint(vanity.publicKey(), gWord, 2, 0);
const gHeld = await read(nft, 'token', [u32(gToken)]);
check(gHeld.owner === vanity.publicKey() && gHeld.crew === 0, `token ${gToken} is on the account, an Ibex`);
check(gHeld.named && (await accountOf(gWord)) === vanity.publicKey(), `the account name ${name(gWord)} points at it`);

// A G sale whose consent came late: YOURS asks the wallet again.
const late = Keypair.random();
await handover(late);
const lateWord = wordIn(late.publicKey(), 8);
const lateToken = await mint(late.publicKey(), lateWord);
check((await read(nft, 'token', [u32(lateToken)])).named === false && (await accountOf(lateWord)) === null, 'without its consent, the token comes and no name');
await sendConsent(late.publicKey(), lateWord, await consent(late.publicKey(), lateWord));
await invoke(operator, nft, 'register_name', [addr(operator.publicKey()), u32(lateToken)]);
check((await read(nft, 'token', [u32(lateToken)])).named && (await accountOf(lateWord)) === late.publicKey(), `the consent comes later, and ${name(lateWord)} follows`);

// An upgrade in place with new art, which the contract's own code froze at the
// first mint: through contracts/migrate, as campaign-deploy.ts upgrades it.
const art = random32();
const migrateHash = await upload(wasm('gaudy_migrate'));
check((await refusal(invoke(admin, nft, 'set_manifest', [bytes(art)]))) !== 'nothing', 'the art is frozen once a token is minted');
await invoke(admin, nft, 'upgrade', [bytes(migrateHash)]);
const onwards = (who: Keypair) => invoke(who, nft, 'migrate', [bytes(placeholderHash), bytes(art), bytes(nftHash)]);
check((await refusal(onwards(squatter))) !== 'nothing', 'a stranger cannot take part in its upgrade');
await onwards(admin);
check(Buffer.from(await read(nft, 'manifest')).equals(Buffer.from(art)), 'the admin upgrades it to other art');
check((await read(nft, 'next')) === lateToken + 1 && (await read(nft, 'token_of_word', [str(cWord)])) === cToken, 'its tokens, their words and its count stay');

// A taken word: a second address that holds the first's three letters.
const firstSalt = random32();
const firstAddress = deploysAt(nft, firstSalt);
const short = wordIn(firstAddress, 3);
await deployC(firstSalt);
await mint(firstAddress, short);
let secondSalt = random32();
while (!deploysAt(nft, secondSalt).slice(1).includes(short)) secondSalt = random32();
const secondAddress = await deployC(secondSalt);
check((await refusal(mint(secondAddress, short))) === '6', `${short} is taken: the address ${secondAddress} is still delivered, without a token`);
check((await read(nft, 'balance', [addr(secondAddress)])) === 0, 'it holds none');

// A squatted name: someone registers the word's name before the sale.
const squatSalt = random32();
const squatAddress = deploysAt(nft, squatSalt);
const squatWord = wordIn(squatAddress, 8);
await invoke(squatter, registry, 'register_contract', [str(name(squatWord)), addr(cAddress), addr(squatter.publicKey())]);
await deployC(squatSalt);
const squatToken = await mint(squatAddress, squatWord);
check((await read(nft, 'token', [u32(squatToken)])).named === false, `${name(squatWord)} was squatted: the token comes without it`);
check((await contractOf(squatWord)) === cAddress, 'the name stays the squatter’s');
const besideSalt = random32();
const beside = deploysAt(nft, besideSalt);
const besideWord = wordIn(beside, 8);
await invoke(squatter, registry, 'register_account', [str(name(besideWord)), addr(squatter.publicKey()), addr(squatter.publicKey())]);
await deployC(besideSalt);
await mint(beside, besideWord);
check((await contractOf(besideWord)) === beside && (await accountOf(besideWord)) === squatter.publicKey(), `an account is named ${name(besideWord)}: the contract gets its own name all the same`);

// A word that cannot be a name: the registry wants a letter first, which a
// prefix would give it.
let digitSalt = random32();
while (!/[2-7]/.test(deploysAt(nft, digitSalt).slice(1, 50))) digitSalt = random32();
const digitAddress = deploysAt(nft, digitSalt);
const at = digitAddress.slice(1, 50).search(/[2-7]/) + 1;
const digitWord = digitAddress.slice(at, at + 6);
await deployC(digitSalt);
const digitToken = await mint(digitAddress, digitWord);
check((await read(nft, 'token', [u32(digitToken)])).named === false, `${digitWord} cannot be a name: the token comes alone`);

// A prefix on the names, set by the admin.
prefix = 'gaudy-';
await invoke(admin, nft, 'set_registry', [addr(registry), str(prefix)]);
const prefixedSalt = random32();
const prefixed = deploysAt(nft, prefixedSalt);
const prefixedWord = wordIn(prefixed, 8);
await deployC(prefixedSalt);
const prefixedToken = await mint(prefixed, prefixedWord);
check((await read(nft, 'token', [u32(prefixedToken)])).named && (await contractOf(prefixedWord)) === prefixed, `${name(prefixedWord)} points at ${prefixed}`);

// Tokens never move, and the supply runs out.
check((await refusal(invoke(wallet, nft, 'transfer', [addr(cAddress), addr(wallet.publicKey()), u32(cToken)]))) === '1', 'a token cannot be transferred');
check((await refusal(invoke(wallet, nft, 'approve', [addr(cAddress), addr(wallet.publicKey()), u32(cToken), u32(latest + 1000)]))) === '1', 'nor approved');
check((await read(nft, 'next')) === SUPPLY, `${SUPPLY} of ${SUPPLY} minted`);
const lastSalt = random32();
const lastAddress = await deployC(lastSalt);
check((await refusal(mint(lastAddress, wordIn(lastAddress, 6)))) === '4', 'the next sale gets its address, and no token: sold out');

console.log('nft smoke passed');
