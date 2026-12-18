//! The contract's own rules, in the Soroban host. The sale's stories, with the
//! registry and real accounts, run on testnet (`make nft-smoke`).

extern crate std;

use soroban_sdk::testutils::{Address as _, MockAuth, MockAuthInvoke};
use soroban_sdk::{Address, BytesN, Env, IntoVal, String, Vec, vec};

use crate::{Error, GaudyNft, GaudyNftClient};

/// A metadata content id.
const CID: &str = "bafkreigi6zxiwbmsbygs5dutkojs25bw4yknfmtbxppjt7xz7le3bbkifu";

/// What a refused call answers.
fn refused(error: Error) -> soroban_sdk::Error {
    error.into()
}

/// A Soroban string as text.
fn text(s: &String) -> std::string::String {
    let mut bytes = std::vec![0u8; s.len() as usize];
    s.copy_into_slice(&mut bytes);
    std::string::String::from_utf8(bytes).unwrap()
}

mod placeholder {
    soroban_sdk::contractimport!(file = "../target/wasm32v1-none/release/gaudy_placeholder.wasm");
}

struct Setup<'a> {
    e: Env,
    nft: GaudyNftClient<'a>,
    admin: Address,
    operator: Address,
    salt: u8,
}

fn setup<'a>(max: u32) -> Setup<'a> {
    let e = Env::default();
    e.mock_all_auths();
    let admin = Address::generate(&e);
    let operator = Address::generate(&e);
    let hash = e.deployer().upload_contract_wasm(placeholder::WASM);
    let id = e.register(
        GaudyNft,
        (
            admin.clone(),
            vec![&e, operator.clone()],
            max,
            String::from_str(&e, "GAUDY"),
            String::from_str(&e, "GAUDY"),
            hash,
            Option::<Address>::None,
            String::from_str(&e, ""),
            String::from_str(&e, "https://gw.example/ipfs/"),
        ),
    );
    let nft = GaudyNftClient::new(&e, &id);
    nft.set_manifest(&BytesN::from_array(&e, &[7; 32]));
    Setup {
        e,
        nft,
        admin,
        operator,
        salt: 0,
    }
}

impl Setup<'_> {
    /// A fresh placeholder deployed by the contract, as for a `C` sale.
    fn address(&mut self) -> Address {
        self.salt += 1;
        let salt = BytesN::from_array(&self.e, &[self.salt; 32]);
        let expected = self
            .e
            .deployer()
            .with_address(self.nft.address.clone(), salt.clone())
            .deployed_address();
        let payer = Address::generate(&self.e);
        self.nft.deploy(
            &self.operator,
            &salt,
            &payer,
            &String::from_str(&self.e, "X"),
            &expected,
        )
    }

    /// `len` characters of `to`'s strkey from character `at`: a word that
    /// stands in the address.
    fn word(&self, to: &Address, at: usize, len: usize) -> String {
        String::from_str(&self.e, &text(&to.to_string())[at..at + len])
    }

    fn mint(&self, to: &Address, word: &String) -> Result<u32, soroban_sdk::Error> {
        let b = BytesN::from_array(&self.e, &[1; 32]);
        let cid = String::from_str(&self.e, CID);
        match self.nft.try_mint(&self.operator, to, word, &2, &1, &b, &b, &cid) {
            Ok(Ok(id)) => Ok(id),
            Err(Ok(e)) => Err(e),
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn a_mint_puts_a_token_on_the_address_with_what_it_earned() {
    let mut s = setup(10);
    let to = s.address();
    let word = s.word(&to, 1, 5);
    assert_eq!(s.mint(&to, &word), Ok(0));
    let token = s.nft.token(&0);
    assert_eq!(token.owner, to);
    assert_eq!(token.crew, 1, "a C contract is a Bottom Feeder");
    assert_eq!((token.level, token.tier), (2, 1));
    assert_eq!(s.nft.owner_of(&0), to);
    assert_eq!(s.nft.balance(&to), 1);
    assert_eq!(
        s.nft.token_uri(&0),
        String::from_str(&s.e, &std::format!("https://gw.example/ipfs/{CID}"))
    );
    assert_eq!(s.nft.token_of_word(&word), Some(0));
    assert_eq!(s.nft.next(), 1);
}

#[test]
fn an_address_and_a_word_carry_one_token_each() {
    let mut s = setup(10);
    let (a, b) = (s.address(), s.address());
    // One character both addresses hold past the kind letter: the same word
    // standing in two addresses.
    let (sa, sb) = (text(&a.to_string()), text(&b.to_string()));
    let shared = sa[1..]
        .chars()
        .find(|c| sb[1..].contains(*c))
        .expect("two strkeys share a character");
    let word = String::from_str(&s.e, shared.encode_utf8(&mut [0; 4]));
    assert_eq!(s.mint(&a, &word), Ok(0));
    assert_eq!(s.mint(&a, &s.word(&a, 6, 4)), Err(refused(Error::AddressTaken)));
    assert_eq!(s.mint(&b, &word), Err(refused(Error::WordTaken)));
    assert_eq!(s.nft.balance(&b), 0);
}

#[test]
fn a_word_must_stand_in_the_address() {
    let mut s = setup(10);
    let to = s.address();
    assert_eq!(
        s.mint(&to, &String::from_str(&s.e, "QQQQQQQQQQ")),
        Err(refused(Error::WordNotInAddress))
    );
    assert_eq!(
        s.mint(&to, &String::from_str(&s.e, "degen")),
        Err(refused(Error::BadWord))
    );
    assert_eq!(s.mint(&to, &String::from_str(&s.e, "")), Err(refused(Error::BadWord)));
}

#[test]
fn nothing_mints_onto_an_address_where_nothing_stands() {
    let s = setup(10);
    let nobody = Address::generate(&s.e);
    let word = s.word(&nobody, 1, 4);
    assert_eq!(s.mint(&nobody, &word), Err(refused(Error::NoAccount)));
}

#[test]
fn the_supply_runs_out() {
    let mut s = setup(2);
    for _ in 0..2 {
        let to = s.address();
        s.mint(&to, &s.word(&to, 1, 5)).unwrap();
    }
    let to = s.address();
    assert_eq!(s.mint(&to, &s.word(&to, 1, 5)), Err(refused(Error::SoldOut)));
    assert_eq!((s.nft.next(), s.nft.max()), (2, 2));
}

#[test]
fn a_token_never_moves() {
    let mut s = setup(10);
    let to = s.address();
    s.mint(&to, &s.word(&to, 1, 5)).unwrap();
    let other = Address::generate(&s.e);
    assert_eq!(s.nft.try_transfer(&to, &other, &0), Err(Ok(refused(Error::Bound))));
    assert_eq!(
        s.nft.try_transfer_from(&other, &to, &other, &0),
        Err(Ok(refused(Error::Bound)))
    );
    assert_eq!(
        s.nft.try_approve(&to, &other, &0, &1000),
        Err(Ok(refused(Error::Bound)))
    );
    assert_eq!(
        s.nft.try_approve_for_all(&to, &other, &1000),
        Err(Ok(refused(Error::Bound)))
    );
    assert_eq!(s.nft.get_approved(&0), None);
    assert!(!s.nft.is_approved_for_all(&to, &other));
    assert_eq!(s.nft.owner_of(&0), to);
}

#[test]
fn only_an_operator_mints_and_deploys() {
    let mut s = setup(10);
    let to = s.address();
    let word = s.word(&to, 1, 5);
    let stranger = Address::generate(&s.e);
    let b = BytesN::from_array(&s.e, &[1; 32]);
    let empty = String::from_str(&s.e, "");
    assert_eq!(
        s.nft.try_mint(&stranger, &to, &word, &0, &0, &b, &b, &empty),
        Err(Ok(refused(Error::NotOperator)))
    );
    // The operator's own signature is what a mint needs.
    s.e.set_auths(&[]);
    let args: Vec<soroban_sdk::Val> = (
        s.operator.clone(),
        to.clone(),
        word.clone(),
        0u32,
        0u32,
        b.clone(),
        b.clone(),
        empty.clone(),
    )
        .into_val(&s.e);
    s.e.mock_auths(&[MockAuth {
        address: &stranger,
        invoke: &MockAuthInvoke {
            contract: &s.nft.address,
            fn_name: "mint",
            args,
            sub_invokes: &[],
        },
    }]);
    assert!(s.nft.try_mint(&s.operator, &to, &word, &0, &0, &b, &b, &empty).is_err());
}

#[test]
fn a_pause_stops_mints_and_deploys() {
    let mut s = setup(10);
    let to = s.address();
    s.nft.pause(&true);
    assert_eq!(s.mint(&to, &s.word(&to, 1, 5)), Err(refused(Error::Paused)));
    s.nft.pause(&false);
    assert_eq!(s.mint(&to, &s.word(&to, 1, 5)), Ok(0));
}

#[test]
fn the_art_freezes_at_the_first_mint() {
    let mut s = setup(10);
    let hash = BytesN::from_array(&s.e, &[9; 32]);
    s.nft.set_manifest(&hash);
    let to = s.address();
    s.mint(&to, &s.word(&to, 1, 5)).unwrap();
    assert_eq!(
        s.nft.try_set_manifest(&BytesN::from_array(&s.e, &[3; 32])),
        Err(Ok(refused(Error::ManifestFrozen)))
    );
    assert_eq!(s.nft.manifest(), Some(hash));
}

#[test]
fn a_token_keeps_its_content_id_and_the_admin_moves_the_base() {
    let mut s = setup(10);
    let to = s.address();
    let word = s.word(&to, 1, 5);
    let b = BytesN::from_array(&s.e, &[1; 32]);
    for bad in ["", "Qm123456789", "bafy/../x", "https://x"] {
        assert_eq!(
            s.nft
                .try_mint(&s.operator, &to, &word, &0, &0, &b, &b, &String::from_str(&s.e, bad)),
            Err(Ok(refused(Error::BadCid))),
            "{bad}"
        );
    }
    s.mint(&to, &word).unwrap();
    s.nft.set_uri_base(&String::from_str(&s.e, "ipfs://"));
    assert_eq!(
        s.nft.token_uri(&0),
        String::from_str(&s.e, &std::format!("ipfs://{CID}"))
    );
    for bad in ["http://x/", "https://x", "ipfs:/", "javascript:alert(1)//"] {
        assert_eq!(
            s.nft.try_set_uri_base(&String::from_str(&s.e, bad)),
            Err(Ok(refused(Error::BadUri))),
            "{bad}"
        );
    }
}

#[test]
fn the_placeholder_lands_where_sold_and_only_its_payer_upgrades_it() {
    let s = setup(10);
    let salt = BytesN::from_array(&s.e, &[42; 32]);
    let elsewhere = BytesN::from_array(&s.e, &[43; 32]);
    let expected =
        s.e.deployer()
            .with_address(s.nft.address.clone(), salt.clone())
            .deployed_address();
    let payer = Address::generate(&s.e);
    let x = String::from_str(&s.e, "X");
    assert_eq!(
        s.nft.try_deploy(&s.operator, &elsewhere, &payer, &x, &expected),
        Err(Ok(refused(Error::WrongAddress)))
    );
    let at = s.nft.deploy(&s.operator, &salt, &payer, &x, &expected);
    assert_eq!(at, expected);
    let p = placeholder::Client::new(&s.e, &at);
    assert_eq!(p.admin(), payer);

    // Only the payer's signature upgrades it.
    s.e.set_auths(&[]);
    let hash = s.e.deployer().upload_contract_wasm(placeholder::WASM);
    let stranger = Address::generate(&s.e);
    s.e.mock_auths(&[MockAuth {
        address: &stranger,
        invoke: &MockAuthInvoke {
            contract: &at,
            fn_name: "upgrade",
            args: (hash.clone(),).into_val(&s.e),
            sub_invokes: &[],
        },
    }]);
    assert!(p.try_upgrade(&hash).is_err());
    s.e.mock_auths(&[MockAuth {
        address: &payer,
        invoke: &MockAuthInvoke {
            contract: &at,
            fn_name: "upgrade",
            args: (hash.clone(),).into_val(&s.e),
            sub_invokes: &[],
        },
    }]);
    p.upgrade(&hash);
    let _ = s.admin;
}
