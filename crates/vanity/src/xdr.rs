//! Raw XDR for exactly the shapes the browser module writes and reads.
//!
//! The browser module builds and checks its transactions without `stellar-xdr`:
//! the WASM stays small, and the module signs only bytes it wrote itself. The
//! readers parse a whole value and refuse anything else, truncated or followed
//! by more bytes. Every shape is tested against `stellar-xdr`, the reference.

use thiserror::Error;

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum XdrError {
    #[error("truncated XDR")]
    Truncated,
    #[error("bytes after the end of the XDR value")]
    Trailing,
    #[error("unexpected XDR: {0}")]
    Unexpected(&'static str),
}

pub(crate) const ENVELOPE_TYPE_TX: u32 = 2;
pub(crate) const KEY_TYPE_ED25519: u32 = 0;
pub(crate) const ASSET_TYPE_NATIVE: u32 = 0;
pub(crate) const PRECOND_NONE: u32 = 0;
pub(crate) const PRECOND_TIME: u32 = 1;
pub(crate) const MEMO_NONE: u32 = 0;
pub(crate) const MEMO_HASH: u32 = 3;
pub(crate) const OP_CREATE_ACCOUNT: u32 = 0;
pub(crate) const OP_PAYMENT: u32 = 1;
pub(crate) const OP_SET_OPTIONS: u32 = 5;
const OP_INVOKE_HOST_FUNCTION: u32 = 24;
pub(crate) const MAX_SIGNATURES: u32 = 20;
const MAX_SIGNERS: u32 = 20;

const LEDGER_ENTRY_ACCOUNT: u32 = 0;
const LEDGER_ENTRY_CONTRACT_DATA: u32 = 6;
const SC_ADDRESS_CONTRACT: u32 = 1;
const SCV_VOID: u32 = 1;
const SCV_U64: u32 = 5;
const SCV_I128: u32 = 10;
const SCV_SYMBOL: u32 = 15;
const SCV_VEC: u32 = 16;
const SCV_MAP: u32 = 17;
const SCV_ADDRESS: u32 = 18;
const SCV_LEDGER_KEY_CONTRACT_INSTANCE: u32 = 20;
const DURABILITY_PERSISTENT: u32 = 1;
const HOST_FUNCTION_INVOKE_CONTRACT: u32 = 0;

const TX_FEE_BUMP_INNER_SUCCESS: i32 = 1;
const TX_SUCCESS: i32 = 0;
const TX_FAILED: i32 = -1;
const TX_FEE_BUMP_INNER_FAILED: i32 = -13;
/// The lowest `TransactionResultCode`, `txFROZEN_KEY_ACCESSED`.
const TX_LOWEST: i32 = -18;
const OP_INNER: i32 = 0;
/// The lowest `OperationResultCode`, `opTOO_MANY_SPONSORING`.
const OP_LOWEST: i32 = -6;
pub const CREATE_ACCOUNT_ALREADY_EXIST: i32 = -4;
/// The operations of a sale, in order, with each one's lowest result code:
/// `PAYMENT_NO_ISSUER`, `CREATE_ACCOUNT_ALREADY_EXIST`,
/// `SET_OPTIONS_AUTH_REVOCABLE_REQUIRED`. A contract sale is the first alone.
const SALE_OPS: [(u32, i32); 3] = [(OP_PAYMENT, -9), (OP_CREATE_ACCOUNT, -4), (OP_SET_OPTIONS, -10)];

/// Writes XDR: big-endian integers, opaque data padded with zeros to 4 bytes.
#[derive(Default)]
pub struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    pub fn new() -> Self {
        Self::default()
    }

    /// A writer that does not reallocate below `capacity` bytes, so a secret
    /// it holds is not left behind in a freed buffer.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            buf: Vec::with_capacity(capacity),
        }
    }

    pub fn u32(&mut self, value: u32) -> &mut Self {
        self.buf.extend_from_slice(&value.to_be_bytes());
        self
    }

    pub fn i32(&mut self, value: i32) -> &mut Self {
        self.buf.extend_from_slice(&value.to_be_bytes());
        self
    }

    pub fn u64(&mut self, value: u64) -> &mut Self {
        self.buf.extend_from_slice(&value.to_be_bytes());
        self
    }

    pub fn i64(&mut self, value: i64) -> &mut Self {
        self.buf.extend_from_slice(&value.to_be_bytes());
        self
    }

    /// Fixed-length opaque data: the bytes, then their padding.
    pub fn fixed(&mut self, bytes: &[u8]) -> &mut Self {
        self.buf.extend_from_slice(bytes);
        self.buf.resize(self.buf.len() + padding(bytes.len()), 0);
        self
    }

    /// Variable-length opaque data: the length, the bytes, their padding.
    pub fn var(&mut self, bytes: &[u8]) -> &mut Self {
        self.u32(u32::try_from(bytes.len()).expect("XDR opaque data under 4 GiB"));
        self.fixed(bytes)
    }

    pub fn string(&mut self, text: &str) -> &mut Self {
        self.var(text.as_bytes())
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }
}

fn padding(len: usize) -> usize {
    (4 - len % 4) % 4
}

/// Reads XDR from a byte slice, refusing truncated data and non-zero padding.
pub struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { rest: bytes }
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8], XdrError> {
        let (head, rest) = self.rest.split_at_checked(len).ok_or(XdrError::Truncated)?;
        self.rest = rest;
        Ok(head)
    }

    fn word(&mut self) -> Result<[u8; 4], XdrError> {
        self.array()
    }

    pub fn u32(&mut self) -> Result<u32, XdrError> {
        self.word().map(u32::from_be_bytes)
    }

    pub fn i32(&mut self) -> Result<i32, XdrError> {
        self.word().map(i32::from_be_bytes)
    }

    pub fn u64(&mut self) -> Result<u64, XdrError> {
        self.array().map(u64::from_be_bytes)
    }

    pub fn i64(&mut self) -> Result<i64, XdrError> {
        self.array().map(i64::from_be_bytes)
    }

    /// An XDR bool, which is also the flag in front of an optional value.
    pub fn bool(&mut self) -> Result<bool, XdrError> {
        match self.u32()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(XdrError::Unexpected("bool")),
        }
    }

    /// Fixed-length opaque data of `len` bytes, then its padding.
    pub fn fixed(&mut self, len: usize) -> Result<&'a [u8], XdrError> {
        let bytes = self.take(len)?;
        if self.take(padding(len))?.iter().any(|&b| b != 0) {
            return Err(XdrError::Unexpected("non-zero padding"));
        }
        Ok(bytes)
    }

    /// Fixed-length opaque data of `N` bytes.
    pub fn array<const N: usize>(&mut self) -> Result<[u8; N], XdrError> {
        self.fixed(N)?.try_into().map_err(|_| XdrError::Truncated)
    }

    /// Variable-length opaque data of at most `max` bytes.
    pub fn var(&mut self, max: u32) -> Result<&'a [u8], XdrError> {
        let len = self.u32()?;
        if len > max {
            return Err(XdrError::Unexpected("opaque data over its maximum length"));
        }
        self.fixed(usize::try_from(len).map_err(|_| XdrError::Truncated)?)
    }

    /// An XDR string of at most `max` bytes, as raw bytes.
    pub fn string(&mut self, max: u32) -> Result<&'a [u8], XdrError> {
        self.var(max)
    }

    /// The length of a variable-length array of at most `max` items.
    pub fn count(&mut self, max: u32) -> Result<u32, XdrError> {
        let count = self.u32()?;
        if count > max {
            return Err(XdrError::Unexpected("array over its maximum length"));
        }
        Ok(count)
    }

    /// Ends the read: the value must have used every byte.
    pub fn finish(self) -> Result<(), XdrError> {
        if self.rest.is_empty() {
            Ok(())
        } else {
            Err(XdrError::Trailing)
        }
    }

    fn tag(&mut self, want: u32, what: &'static str) -> Result<(), XdrError> {
        if self.u32()? == want {
            Ok(())
        } else {
            Err(XdrError::Unexpected(what))
        }
    }

    /// A `PublicKey` (`AccountID`, `NodeID`): only ed25519 exists.
    fn public_key(&mut self) -> Result<[u8; 32], XdrError> {
        self.tag(KEY_TYPE_ED25519, "public key type")?;
        self.array()
    }

    /// An `ExtensionPoint` or another union whose only arm is `case 0: void`.
    fn void_ext(&mut self, what: &'static str) -> Result<(), XdrError> {
        self.tag(0, what)
    }
}

/// `LedgerKey::Account`, for RPC `getLedgerEntries`.
pub fn account_key(public: &[u8; 32]) -> Vec<u8> {
    let mut w = Writer::with_capacity(40);
    w.u32(LEDGER_ENTRY_ACCOUNT).u32(KEY_TYPE_ED25519).fixed(public);
    w.into_bytes()
}

/// `LedgerKey::ContractData` of a contract's instance, the persistent entry
/// keyed `ScVal::LedgerKeyContractInstance`: it exists once the contract is
/// deployed.
pub fn contract_instance_key(contract_id: &[u8; 32]) -> Vec<u8> {
    let mut w = Writer::with_capacity(48);
    w.u32(LEDGER_ENTRY_CONTRACT_DATA)
        .u32(SC_ADDRESS_CONTRACT)
        .fixed(contract_id)
        .u32(SCV_LEDGER_KEY_CONTRACT_INSTANCE)
        .u32(DURABILITY_PERSISTENT);
    w.into_bytes()
}

/// The sequence number of an account, from the `LedgerEntryData` that
/// `getLedgerEntries` returns for its key.
pub fn account_seq(ledger_entry_data: &[u8]) -> Result<i64, XdrError> {
    let mut r = Reader::new(ledger_entry_data);
    r.tag(LEDGER_ENTRY_ACCOUNT, "not an account entry")?;
    r.public_key()?;
    r.i64()?; // balance
    let seq = r.i64()?;
    r.u32()?; // numSubEntries
    if r.bool()? {
        r.public_key()?; // inflationDest
    }
    r.u32()?; // flags
    r.string(32)?; // homeDomain
    r.array::<4>()?; // thresholds
    for _ in 0..r.count(MAX_SIGNERS)? {
        signer_key(&mut r)?;
        r.u32()?; // weight
    }
    match r.u32()? {
        0 => {}
        1 => {
            r.i64()?; // liabilities.buying
            r.i64()?; // liabilities.selling
            match r.u32()? {
                0 => {}
                2 => {
                    r.u32()?; // numSponsored
                    r.u32()?; // numSponsoring
                    for _ in 0..r.count(MAX_SIGNERS)? {
                        if r.bool()? {
                            r.public_key()?;
                        }
                    }
                    match r.u32()? {
                        0 => {}
                        3 => {
                            r.void_ext("account extension v3")?;
                            r.u32()?; // seqLedger
                            r.u64()?; // seqTime
                        }
                        _ => return Err(XdrError::Unexpected("account extension v2")),
                    }
                }
                _ => return Err(XdrError::Unexpected("account extension v1")),
            }
        }
        _ => return Err(XdrError::Unexpected("account extension")),
    }
    r.finish()?;
    Ok(seq)
}

fn signer_key(r: &mut Reader) -> Result<(), XdrError> {
    match r.u32()? {
        // ed25519, pre-authorized transaction, hash(x)
        0..=2 => {
            r.array::<32>()?;
        }
        // ed25519 signed payload
        3 => {
            r.array::<32>()?;
            r.var(64)?;
        }
        _ => return Err(XdrError::Unexpected("signer key type")),
    }
    Ok(())
}

/// The base reserve in stroops, from a `LedgerHeader` (`getLatestLedger`
/// `headerXdr`).
pub fn base_reserve(header: &[u8]) -> Result<u32, XdrError> {
    let mut r = Reader::new(header);
    r.u32()?; // ledgerVersion
    r.array::<32>()?; // previousLedgerHash
    // scpValue
    r.array::<32>()?; // txSetHash
    r.u64()?; // closeTime
    for _ in 0..r.count(6)? {
        r.var(128)?; // an encoded LedgerUpgrade
    }
    match r.u32()? {
        // STELLAR_VALUE_BASIC
        0 => {}
        // STELLAR_VALUE_SIGNED
        1 => close_value_signature(&mut r)?,
        // STELLAR_VALUE_EMPTY_TX_SET
        2 => {
            r.array::<32>()?; // txSetHash
            r.array::<32>()?; // previousLedgerHash
            r.u32()?; // previousLedgerVersion
            close_value_signature(&mut r)?;
        }
        // STELLAR_VALUE_SIGNED_MS
        3 => {
            r.u64()?; // closeTimeMs
            close_value_signature(&mut r)?;
        }
        // STELLAR_VALUE_EMPTY_TX_SET_MS
        4 => {
            r.u64()?; // closeTimeMs
            r.array::<32>()?; // txSetHash
            r.array::<32>()?; // previousLedgerHash
            r.u32()?; // previousLedgerVersion
            close_value_signature(&mut r)?;
        }
        _ => return Err(XdrError::Unexpected("stellar value type")),
    }
    r.array::<32>()?; // txSetResultHash
    r.array::<32>()?; // bucketListHash
    r.u32()?; // ledgerSeq
    r.i64()?; // totalCoins
    r.i64()?; // feePool
    r.u32()?; // inflationSeq
    r.u64()?; // idPool
    r.u32()?; // baseFee
    let reserve = r.u32()?;
    r.u32()?; // maxTxSetSize
    for _ in 0..4 {
        r.array::<32>()?; // skipList
    }
    match r.u32()? {
        0 => {}
        1 => {
            r.u32()?; // flags
            r.void_ext("ledger header extension v1")?;
        }
        _ => return Err(XdrError::Unexpected("ledger header extension")),
    }
    r.finish()?;
    Ok(reserve)
}

fn close_value_signature(r: &mut Reader) -> Result<(), XdrError> {
    r.public_key()?; // nodeID
    r.var(64)?; // signature
    Ok(())
}

/// Reflector's `Asset` argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OracleAsset<'a> {
    /// An off-chain symbol, as `XLM` or `EUR`.
    Other(&'a str),
    /// A Stellar asset, by its contract id.
    Stellar([u8; 32]),
}

/// An unsigned `TransactionEnvelope` from `source` that calls the Reflector
/// contract `oracle`, for RPC `simulateTransaction`: `lastprice(asset)`, or
/// `price(asset, at)` for the record at Unix time `at`. Fee 100, sequence 0,
/// no memo: RPC needs neither a sequence nor a fee to simulate, and the
/// envelope is never submitted. Refuses a symbol Soroban would not accept.
pub fn oracle_call(
    source: &[u8; 32],
    oracle: &[u8; 32],
    asset: OracleAsset,
    at: Option<u64>,
) -> Result<Vec<u8>, XdrError> {
    let mut w = Writer::new();
    w.u32(ENVELOPE_TYPE_TX)
        .u32(KEY_TYPE_ED25519)
        .fixed(source)
        .u32(100) // fee
        .i64(0) // seqNum
        .u32(PRECOND_NONE)
        .u32(MEMO_NONE)
        .u32(1) // one operation
        .u32(0) // without its own source
        .u32(OP_INVOKE_HOST_FUNCTION)
        .u32(HOST_FUNCTION_INVOKE_CONTRACT)
        .u32(SC_ADDRESS_CONTRACT)
        .fixed(oracle);
    match at {
        None => {
            w.string(checked_symbol("lastprice")?).u32(1);
        }
        Some(_) => {
            w.string(checked_symbol("price")?).u32(2);
        }
    }
    // A contract enum is a vec of the variant's name and its fields.
    w.u32(SCV_VEC).u32(1).u32(2);
    match asset {
        OracleAsset::Other(code) => {
            symbol(&mut w, "Other")?;
            symbol(&mut w, code)?;
        }
        OracleAsset::Stellar(contract) => {
            symbol(&mut w, "Stellar")?;
            w.u32(SCV_ADDRESS).u32(SC_ADDRESS_CONTRACT).fixed(&contract);
        }
    }
    if let Some(at) = at {
        w.u32(SCV_U64).u64(at);
    }
    w.u32(0) // auth entries
        .u32(0) // transaction ext
        .u32(0); // signatures
    Ok(w.into_bytes())
}

/// A Soroban symbol: at most 32 characters of `[A-Za-z0-9_]`.
fn checked_symbol(text: &str) -> Result<&str, XdrError> {
    if text.len() <= 32 && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        Ok(text)
    } else {
        Err(XdrError::Unexpected("not a Soroban symbol"))
    }
}

fn symbol(w: &mut Writer, text: &str) -> Result<(), XdrError> {
    w.u32(SCV_SYMBOL).string(checked_symbol(text)?);
    Ok(())
}

/// Reflector's `Option<PriceData>`, the `retval` ScVal of a simulated
/// `lastprice` or `price`: `Void` is `None`, the map `{price: I128,
/// timestamp: U64}` is `Some((price, timestamp))`. A contract struct is a map
/// sorted by key, so exactly those two entries in that order are accepted.
pub fn price_data(sc_val: &[u8]) -> Result<Option<(i128, u64)>, XdrError> {
    let mut r = Reader::new(sc_val);
    let value = match r.u32()? {
        SCV_VOID => None,
        SCV_MAP => {
            if !r.bool()? || r.u32()? != 2 {
                return Err(XdrError::Unexpected("PriceData has two fields"));
            }
            map_key(&mut r, b"price")?;
            r.tag(SCV_I128, "price is an i128")?;
            let hi = r.i64()?;
            let lo = r.u64()?;
            map_key(&mut r, b"timestamp")?;
            r.tag(SCV_U64, "timestamp is a u64")?;
            let timestamp = r.u64()?;
            Some(((i128::from(hi) << 64) | i128::from(lo), timestamp))
        }
        _ => return Err(XdrError::Unexpected("neither PriceData nor void")),
    };
    r.finish()?;
    Ok(value)
}

fn map_key(r: &mut Reader, name: &[u8]) -> Result<(), XdrError> {
    r.tag(SCV_SYMBOL, "map key is a symbol")?;
    if r.string(32)? == name {
        Ok(())
    } else {
        Err(XdrError::Unexpected("PriceData field"))
    }
}

/// One operation's result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpResult {
    /// The operation ran: its `OperationType` and its own result code, 0 for
    /// success (`CREATE_ACCOUNT_ALREADY_EXIST` is -4 for `CreateAccount`).
    Ran { op: u32, code: i32 },
    /// It could not run: an `OperationResultCode`, as `opBAD_AUTH` (-1) or
    /// `opTOO_MANY_SUBENTRIES` (-4). The codes overlap with those of `Ran`.
    NotRun(i32),
}

/// What happened to a sale transaction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Applied, every operation succeeded.
    Success { fee_charged: i64 },
    /// Not applied: the `TransactionResultCode` and, for `txFAILED`, each
    /// operation's result.
    Failed {
        fee_charged: i64,
        code: i32,
        ops: Vec<OpResult>,
    },
}

impl Outcome {
    /// `CreateAccount` failed because the account exists: the address is
    /// taken.
    pub fn account_exists(&self) -> bool {
        let taken = OpResult::Ran {
            op: OP_CREATE_ACCOUNT,
            code: CREATE_ACCOUNT_ALREADY_EXIST,
        };
        matches!(self, Self::Failed { ops, .. } if ops.contains(&taken))
    }
}

/// A sale's `TransactionResult` (`getTransaction` `resultXdr`): one payment,
/// or payment, `CreateAccount` and `SetOptions`. Other shapes are refused.
///
/// We never submit a fee bump, but anyone who sees a signed sale can wrap it
/// in one, and the network then reports the sale's own result inside it.
pub fn outcome(result: &[u8]) -> Result<Outcome, XdrError> {
    let mut r = Reader::new(result);
    let mut fee_charged = r.i64()?;
    let mut code = r.i32()?;
    let bumped = match code {
        TX_FEE_BUMP_INNER_SUCCESS => Some(true),
        TX_FEE_BUMP_INNER_FAILED => Some(false),
        _ => None,
    };
    if let Some(success) = bumped {
        r.array::<32>()?; // the sale's hash
        fee_charged = r.i64()?;
        code = r.i32()?;
        if success != (code == TX_SUCCESS) {
            return Err(XdrError::Unexpected("a fee bump unlike its transaction"));
        }
    }
    let ops = match code {
        TX_SUCCESS | TX_FAILED => {
            let count = r.u32()?;
            if count != 1 && count != 3 {
                return Err(XdrError::Unexpected("not the result of a sale"));
            }
            let mut ops = Vec::with_capacity(3);
            for &(want, lowest) in SALE_OPS.iter().take(count as usize) {
                ops.push(match r.i32()? {
                    OP_INNER => {
                        let op = r.u32()?;
                        let code = r.i32()?;
                        if op != want || !(lowest..=0).contains(&code) {
                            return Err(XdrError::Unexpected("not the result of a sale"));
                        }
                        OpResult::Ran { op, code }
                    }
                    code @ OP_LOWEST..OP_INNER => OpResult::NotRun(code),
                    _ => return Err(XdrError::Unexpected("operation result code")),
                });
            }
            ops
        }
        TX_FEE_BUMP_INNER_FAILED => return Err(XdrError::Unexpected("a fee bump in a fee bump")),
        TX_LOWEST..TX_FAILED => Vec::new(),
        _ => return Err(XdrError::Unexpected("transaction result code")),
    };
    r.void_ext("transaction result extension")?;
    if bumped.is_some() {
        r.void_ext("fee bump result extension")?;
    }
    r.finish()?;
    let all_ran = ops.iter().all(|op| matches!(op, OpResult::Ran { code: 0, .. }));
    Ok(if code == TX_SUCCESS && all_ran {
        Outcome::Success { fee_charged }
    } else {
        Outcome::Failed { fee_charged, code, ops }
    })
}

#[cfg(test)]
mod tests {
    use stellar_xdr::{
        AccountEntry, AccountEntryExt, AccountEntryExtensionV1, AccountEntryExtensionV1Ext, AccountEntryExtensionV2,
        AccountEntryExtensionV2Ext, AccountEntryExtensionV3, AccountId, ContractDataDurability, ContractId,
        CreateAccountResult, ExtensionPoint, Hash, HostFunction, InnerTransactionResult, InnerTransactionResultExt,
        InnerTransactionResultPair, InnerTransactionResultResult, Int128Parts, InvokeContractArgs,
        InvokeHostFunctionOp, LedgerCloseValueSignature, LedgerEntryData, LedgerHeader, LedgerHeaderExt,
        LedgerHeaderExtensionV1, LedgerHeaderExtensionV1Ext, LedgerKey, LedgerKeyAccount, LedgerKeyContractData,
        Liabilities, Limits, Memo, MuxedAccount, NodeId, Operation, OperationBody, OperationResult, OperationResultTr,
        PaymentResult, Preconditions, PublicKey, ReadXdr, ScAddress, ScMap, ScMapEntry, ScSymbol, ScVal, ScVec,
        SequenceNumber, SetOptionsResult, Signature, Signer, SignerKey, SignerKeyEd25519SignedPayload,
        SponsorshipDescriptor, StellarValue, StellarValueExt, StellarValueProposedMsValue, StellarValueProposedValue,
        StellarValueSignedMsValue, String32, Thresholds, TimePoint, TimePointMs, Transaction, TransactionEnvelope,
        TransactionExt, TransactionResult, TransactionResultExt, TransactionResultResult, TransactionV1Envelope,
        TtlEntry, Uint256, UpgradeType, VecM, WriteXdr,
    };

    use super::*;

    fn bytes(value: &impl WriteXdr) -> Vec<u8> {
        value.to_xdr(Limits::none()).unwrap()
    }

    fn account_id(byte: u8) -> AccountId {
        AccountId(PublicKey::PublicKeyTypeEd25519(Uint256([byte; 32])))
    }

    fn sym(text: &str) -> ScVal {
        ScVal::Symbol(ScSymbol(text.try_into().unwrap()))
    }

    /// A reader refuses the value cut short by a byte, or followed by 4 more.
    fn refuses_cut_and_padded<T: std::fmt::Debug>(read: impl Fn(&[u8]) -> Result<T, XdrError>, xdr: &[u8]) {
        assert_eq!(read(&xdr[..xdr.len() - 1]).unwrap_err(), XdrError::Truncated);
        assert_eq!(read(&[xdr, &[0; 4]].concat()).unwrap_err(), XdrError::Trailing);
    }

    #[test]
    fn ledger_keys_match_stellar_xdr() {
        let key = [7u8; 32];
        assert_eq!(
            account_key(&key),
            bytes(&LedgerKey::Account(LedgerKeyAccount {
                account_id: account_id(7)
            }))
        );
        assert_eq!(
            contract_instance_key(&key),
            bytes(&LedgerKey::ContractData(LedgerKeyContractData {
                contract: ScAddress::Contract(ContractId(Hash(key))),
                key: ScVal::LedgerKeyContractInstance,
                durability: ContractDataDurability::Persistent,
            }))
        );
    }

    #[test]
    fn oracle_calls_match_stellar_xdr() {
        let source =
            stellar_strkey::ed25519::PublicKey::from_string("GBUVCM6XH3ZXP66L6YFF7OVIGXSQ5JB2SLNC45Q2GBFCGDIGVBMZ5HQI")
                .unwrap()
                .0;
        let oracle = stellar_strkey::Contract::from_string("CCYOZJCOPG34LLQQ7N24YXBM7LL62R7ONMZ3G6WZAAYPB5OYKOMJRN63")
            .unwrap()
            .0;
        // `stellar contract invoke --build-only -- lastprice --asset '{"Other":"XLM"}'`
        // on testnet, with the fee set to 100 and the sequence to 0.
        let cli = TransactionEnvelope::from_xdr_base64(
            "AAAAAgAAAABpUTPXPvN3+8v2Cl+6qDXlDqQ6ktoudhowSiMNBqhZngAAAGQAAAAAAAAAAAAAAAAAAAAAAAAAAQAAAAAAAAAYAAAAAAAAAAGw7KROebfFrhD7dcxcLPrX7UfuazOzetkAMPD12FOYmAAAAAlsYXN0cHJpY2UAAAAAAAABAAAAEAAAAAEAAAACAAAADwAAAAVPdGhlcgAAAAAAAA8AAAADWExNAAAAAAAAAAAAAAAAAA==",
            Limits::none(),
        )
        .unwrap();
        assert_eq!(
            oracle_call(&source, &oracle, OracleAsset::Other("XLM"), None).unwrap(),
            bytes(&cli)
        );

        // Both assets and both functions, against the same calls built with stellar-xdr.
        let token = [3u8; 32];
        for (asset, variant, value) in [
            (OracleAsset::Other("EUR"), "Other", sym("EUR")),
            (
                OracleAsset::Stellar(token),
                "Stellar",
                ScVal::Address(ScAddress::Contract(ContractId(Hash(token)))),
            ),
        ] {
            let arg = ScVal::Vec(Some(ScVec(vec![sym(variant), value].try_into().unwrap())));
            for at in [None, Some(1_795_697_400)] {
                let (function, args) = match at {
                    None => ("lastprice", vec![arg.clone()]),
                    Some(t) => ("price", vec![arg.clone(), ScVal::U64(t)]),
                };
                let call = InvokeContractArgs {
                    contract_address: ScAddress::Contract(ContractId(Hash(oracle))),
                    function_name: ScSymbol(function.try_into().unwrap()),
                    args: args.try_into().unwrap(),
                };
                let tx = Transaction {
                    source_account: MuxedAccount::Ed25519(Uint256(source)),
                    fee: 100,
                    seq_num: SequenceNumber(0),
                    cond: Preconditions::None,
                    memo: Memo::None,
                    operations: vec![Operation {
                        source_account: None,
                        body: OperationBody::InvokeHostFunction(InvokeHostFunctionOp {
                            host_function: HostFunction::InvokeContract(call),
                            auth: VecM::default(),
                        }),
                    }]
                    .try_into()
                    .unwrap(),
                    ext: TransactionExt::V0,
                };
                let envelope = TransactionEnvelope::Tx(TransactionV1Envelope {
                    tx,
                    signatures: VecM::default(),
                });
                assert_eq!(oracle_call(&source, &oracle, asset, at).unwrap(), bytes(&envelope));
            }
        }
        assert!(oracle_call(&source, &oracle, OracleAsset::Other("X-LM"), None).is_err());
    }

    #[test]
    fn reads_account_entries() {
        let plain = AccountEntry {
            account_id: account_id(1),
            balance: 100_000_000,
            seq_num: SequenceNumber(42),
            num_sub_entries: 0,
            inflation_dest: None,
            flags: 0,
            home_domain: Default::default(),
            thresholds: Thresholds([1, 0, 0, 0]),
            signers: VecM::default(),
            ext: AccountEntryExt::V0,
        };
        let signer = |key| Signer { key, weight: 1 };
        let full = AccountEntry {
            seq_num: SequenceNumber(7_700_000_123_456),
            num_sub_entries: 4,
            inflation_dest: Some(account_id(2)),
            flags: 1,
            home_domain: String32("gaudy.dev".try_into().unwrap()),
            thresholds: Thresholds([0, 1, 1, 1]),
            signers: vec![
                signer(SignerKey::Ed25519(Uint256([3; 32]))),
                signer(SignerKey::PreAuthTx(Uint256([4; 32]))),
                signer(SignerKey::HashX(Uint256([5; 32]))),
                signer(SignerKey::Ed25519SignedPayload(SignerKeyEd25519SignedPayload {
                    ed25519: Uint256([6; 32]),
                    payload: vec![1, 2, 3, 4, 5].try_into().unwrap(),
                })),
            ]
            .try_into()
            .unwrap(),
            ext: AccountEntryExt::V1(AccountEntryExtensionV1 {
                liabilities: Liabilities { buying: 1, selling: 2 },
                ext: AccountEntryExtensionV1Ext::V2(AccountEntryExtensionV2 {
                    num_sponsored: 1,
                    num_sponsoring: 2,
                    signer_sponsoring_i_ds: vec![
                        SponsorshipDescriptor(Some(account_id(8))),
                        SponsorshipDescriptor(None),
                        SponsorshipDescriptor(None),
                        SponsorshipDescriptor(None),
                    ]
                    .try_into()
                    .unwrap(),
                    ext: AccountEntryExtensionV2Ext::V3(AccountEntryExtensionV3 {
                        ext: ExtensionPoint::V0,
                        seq_ledger: 1_000,
                        seq_time: TimePoint(1_795_697_400),
                    }),
                }),
            }),
            ..plain.clone()
        };
        for (entry, seq) in [(plain, 42), (full, 7_700_000_123_456)] {
            let xdr = bytes(&LedgerEntryData::Account(entry));
            assert_eq!(account_seq(&xdr), Ok(seq));
            refuses_cut_and_padded(account_seq, &xdr);
        }
        let ttl = LedgerEntryData::Ttl(TtlEntry {
            key_hash: Hash([0; 32]),
            live_until_ledger_seq: 1,
        });
        assert!(account_seq(&bytes(&ttl)).is_err());
    }

    #[test]
    fn reads_ledger_headers() {
        let signature = || LedgerCloseValueSignature {
            node_id: NodeId(PublicKey::PublicKeyTypeEd25519(Uint256([5; 32]))),
            signature: Signature(vec![9; 64].try_into().unwrap()),
        };
        let exts = [
            StellarValueExt::Basic,
            StellarValueExt::Signed(signature()),
            StellarValueExt::EmptyTxSet(StellarValueProposedValue {
                tx_set_hash: Hash([1; 32]),
                previous_ledger_hash: Hash([2; 32]),
                previous_ledger_version: 25,
                lc_value_signature: signature(),
            }),
            StellarValueExt::SignedMs(StellarValueSignedMsValue {
                close_time_ms: TimePointMs(1_795_697_400_123),
                lc_value_signature: signature(),
            }),
            StellarValueExt::EmptyTxSetMs(StellarValueProposedMsValue {
                close_time_ms: TimePointMs(1_795_697_400_123),
                tx_set_hash: Hash([1; 32]),
                previous_ledger_hash: Hash([2; 32]),
                previous_ledger_version: 25,
                lc_value_signature: signature(),
            }),
        ];
        for (i, ext) in (0u32..).zip(exts) {
            let header = LedgerHeader {
                ledger_version: 25,
                previous_ledger_hash: Hash([1; 32]),
                scp_value: StellarValue {
                    tx_set_hash: Hash([2; 32]),
                    close_time: TimePoint(1_795_697_400),
                    // An upgrade of 8 bytes and one of 3, which is padded.
                    upgrades: vec![
                        UpgradeType(vec![0, 0, 0, 1, 0, 0, 0, 25].try_into().unwrap()),
                        UpgradeType(vec![7, 7, 7].try_into().unwrap()),
                    ]
                    .try_into()
                    .unwrap(),
                    ext,
                },
                tx_set_result_hash: Hash([3; 32]),
                bucket_list_hash: Hash([4; 32]),
                ledger_seq: 1_234_567,
                total_coins: 1_000_000_000_000_000_000,
                fee_pool: 12_345,
                inflation_seq: 0,
                id_pool: 99,
                base_fee: 100,
                base_reserve: 5_000_000 + i,
                max_tx_set_size: 1_000,
                skip_list: [Hash([6; 32]), Hash([7; 32]), Hash([8; 32]), Hash([9; 32])],
                ext: if i % 2 == 0 {
                    LedgerHeaderExt::V0
                } else {
                    LedgerHeaderExt::V1(LedgerHeaderExtensionV1 {
                        flags: 1,
                        ext: LedgerHeaderExtensionV1Ext::V0,
                    })
                },
            };
            let xdr = bytes(&header);
            assert_eq!(base_reserve(&xdr), Ok(5_000_000 + i));
            refuses_cut_and_padded(base_reserve, &xdr);
        }
    }

    #[test]
    fn reads_price_data() {
        // Testnet `lastprice(Other(XLM))`, simulated on 2026-11-26.
        let live = ScVal::from_xdr_base64(
            "AAAAEQAAAAEAAAACAAAADwAAAAVwcmljZQAAAAAAAAoAAAAAAAAAAAAAC5kC1MSAAAAADwAAAAl0aW1lc3RhbXAAAAAAAAAFAAAAAGsIKvg=",
            Limits::none(),
        )
        .unwrap();
        assert_eq!(price_data(&bytes(&live)), Ok(Some((12_751_805_400_192, 1_795_697_400))));
        let wide = ScVal::Map(Some(ScMap(
            vec![
                ScMapEntry {
                    key: sym("price"),
                    val: ScVal::I128(Int128Parts { hi: 2, lo: 3 }),
                },
                ScMapEntry {
                    key: sym("timestamp"),
                    val: ScVal::U64(7),
                },
            ]
            .try_into()
            .unwrap(),
        )));
        assert_eq!(price_data(&bytes(&wide)), Ok(Some(((2 << 64) + 3, 7))));
        refuses_cut_and_padded(price_data, &bytes(&wide));
        // `lastprice(Other(NOPE))`: an asset the oracle does not quote.
        assert_eq!(price_data(&bytes(&ScVal::Void)), Ok(None));
        assert!(price_data(&bytes(&ScVal::U32(14))).is_err());
    }

    #[test]
    fn reads_transaction_results() {
        let result = |result| {
            bytes(&TransactionResult {
                fee_charged: 300,
                result,
                ext: TransactionResultExt::V0,
            })
        };
        let ops = |ops: Vec<OperationResult>| ops.try_into().unwrap();
        let pay = |r| OperationResult::OpInner(OperationResultTr::Payment(r));
        let create = |r| OperationResult::OpInner(OperationResultTr::CreateAccount(r));
        let set = |r| OperationResult::OpInner(OperationResultTr::SetOptions(r));
        let ran = |op, code| OpResult::Ran { op, code };
        let failed = |code, ops| Outcome::Failed {
            fee_charged: 300,
            code,
            ops,
        };
        let success = Outcome::Success { fee_charged: 300 };
        let cases = [
            (
                TransactionResultResult::TxSuccess(ops(vec![pay(PaymentResult::Success)])),
                success.clone(),
                false,
            ),
            (
                TransactionResultResult::TxSuccess(ops(vec![
                    pay(PaymentResult::Success),
                    create(CreateAccountResult::Success),
                    set(SetOptionsResult::Success),
                ])),
                success,
                false,
            ),
            (
                TransactionResultResult::TxFailed(ops(vec![
                    pay(PaymentResult::Success),
                    create(CreateAccountResult::AlreadyExist),
                    set(SetOptionsResult::Success),
                ])),
                failed(-1, vec![ran(1, 0), ran(0, -4), ran(5, 0)]),
                true,
            ),
            // -4 from another operation is not a taken address.
            (
                TransactionResultResult::TxFailed(ops(vec![pay(PaymentResult::SrcNotAuthorized)])),
                failed(-1, vec![ran(1, -4)]),
                false,
            ),
            (
                TransactionResultResult::TxFailed(ops(vec![
                    pay(PaymentResult::Underfunded),
                    OperationResult::OpTooManySubentries,
                    OperationResult::OpBadAuth,
                ])),
                failed(-1, vec![ran(1, -2), OpResult::NotRun(-4), OpResult::NotRun(-1)]),
                false,
            ),
            (TransactionResultResult::TxBadSeq, failed(-5, vec![]), false),
            (TransactionResultResult::TxTooLate, failed(-3, vec![]), false),
        ];
        for (code, want, taken) in cases {
            let xdr = result(code);
            let got = outcome(&xdr).unwrap();
            assert_eq!(got.account_exists(), taken, "{got:?}");
            assert_eq!(got, want);
            refuses_cut_and_padded(outcome, &xdr);
        }
        // Wrapped by someone else in a fee bump: the sale's own result.
        let inner = |result| InnerTransactionResultPair {
            transaction_hash: Hash([0; 32]),
            result: InnerTransactionResult {
                fee_charged: 300,
                result,
                ext: InnerTransactionResultExt::V0,
            },
        };
        let paid = || InnerTransactionResultResult::TxSuccess(ops(vec![pay(PaymentResult::Success)]));
        let bumped = result(TransactionResultResult::TxFeeBumpInnerSuccess(inner(paid())));
        assert_eq!(outcome(&bumped), Ok(Outcome::Success { fee_charged: 300 }));
        refuses_cut_and_padded(outcome, &bumped);
        let late = inner(InnerTransactionResultResult::TxTooLate);
        let late = result(TransactionResultResult::TxFeeBumpInnerFailed(late));
        assert_eq!(outcome(&late), Ok(failed(-3, vec![])));
        let contradicts = result(TransactionResultResult::TxFeeBumpInnerFailed(inner(paid())));
        assert!(outcome(&contradicts).is_err());
    }
}
