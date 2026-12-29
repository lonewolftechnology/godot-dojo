//! A plain Starknet account: an address and its private key, signing locally.
//! Exposed to C++ through the C functions declared in `include/tools/account_ffi.h`.

use std::ffi::{c_char, CStr, CString};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use starknet::accounts::{Account as _, ConnectedAccount as _, ExecutionEncoding, SingleOwnerAccount};
use starknet::core::types::{BlockId, BlockTag, Call, ExecutionResult, Felt};
use starknet::core::utils::get_selector_from_name;
use starknet::providers::jsonrpc::{HttpTransport, JsonRpcClient};
use starknet::providers::{Provider, Url};
use starknet::signers::{LocalWallet, SigningKey};
use tokio::runtime::Runtime;

const RECEIPT_POLL: Duration = Duration::from_millis(20);
const RECEIPT_TIMEOUT: Duration = Duration::from_secs(10);

pub struct GdAccount {
    inner: SingleOwnerAccount<JsonRpcClient<HttpTransport>, LocalWallet>,
    chain_id: Felt,
}

/// One contract call. `calldata` points to `calldata_len` hex felts.
#[repr(C)]
pub struct GdCall {
    contract_address: *const c_char,
    entrypoint: *const c_char,
    calldata: *const *const c_char,
    calldata_len: usize,
}

fn runtime() -> &'static Runtime {
    static RUNTIME: OnceLock<Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("failed to create the Tokio runtime")
    })
}

fn felt(name: &str, value: &str) -> Result<Felt, String> {
    // The value isn't repeated: it can be the private key.
    Felt::from_hex(value).map_err(|_| format!("Invalid input: {name} is not a hex felt"))
}

impl GdAccount {
    fn connect(rpc_url: &str, private_key: &str, address: &str) -> Result<Self, String> {
        let key = felt("private key", private_key)?;
        let address = felt("address", address)?;
        let url = Url::parse(rpc_url).map_err(|e| format!("Invalid input: RPC URL: {e}"))?;
        let provider = JsonRpcClient::new(HttpTransport::new(url));
        let chain_id = runtime()
            .block_on(provider.chain_id())
            .map_err(|e| format!("Network error: {e}"))?;
        let signer = LocalWallet::from(SigningKey::from_secret_scalar(key));
        let mut inner =
            SingleOwnerAccount::new(provider, signer, address, chain_id, ExecutionEncoding::New);
        // Nonces count the transactions of the block being built, so calls can follow each other
        // without waiting for it to close.
        inner.set_block_id(BlockId::Tag(BlockTag::PreConfirmed));
        Ok(Self { inner, chain_id })
    }

    /// Sends the calls and waits for their transaction to run: the next one is checked against
    /// the chain's state when it is sent, so it has to see what this one did.
    fn execute(&self, calls: Vec<Call>) -> Result<Felt, String> {
        runtime().block_on(async {
            let hash = self
                .inner
                .execute_v3(calls)
                .send()
                .await
                .map_err(|e| format!("Execution error: {e}"))?
                .transaction_hash;
            let deadline = Instant::now() + RECEIPT_TIMEOUT;
            while Instant::now() < deadline {
                // Any error is "not yet": a node that doesn't know the hash, or a lost request.
                if let Ok(found) = self.inner.provider().get_transaction_receipt(hash).await {
                    return outcome(hash, found.receipt.execution_result());
                }
                tokio::time::sleep(RECEIPT_POLL).await;
            }
            // Sent, and it may still run.
            Ok(hash)
        })
    }
}

/// A transaction can pass the check when it is sent and still fail when it runs.
fn outcome(hash: Felt, result: &ExecutionResult) -> Result<Felt, String> {
    match result {
        ExecutionResult::Succeeded => Ok(hash),
        ExecutionResult::Reverted { reason } => {
            Err(format!("Execution error: TransactionExecutionError: {hash:#x} reverted: {reason}"))
        }
    }
}

fn call(contract_address: &str, entrypoint: &str, calldata: &[&str]) -> Result<Call, String> {
    Ok(Call {
        to: felt("contract address", contract_address)?,
        selector: get_selector_from_name(entrypoint)
            .map_err(|_| format!("Invalid input: entrypoint {entrypoint:?}"))?,
        calldata: calldata
            .iter()
            .map(|v| felt(&format!("calldata {v:?}"), v))
            .collect::<Result<_, _>>()?,
    })
}

unsafe fn text<'a>(p: *const c_char) -> Result<&'a str, String> {
    if p.is_null() {
        return Err("Invalid input: null string".into());
    }
    unsafe { CStr::from_ptr(p) }
        .to_str()
        .map_err(|_| "Invalid input: not UTF-8".into())
}

fn to_c(s: String) -> *mut c_char {
    CString::new(s.replace('\0', " ")).unwrap().into_raw()
}

/// Puts the error in `*error` (freed with `gd_string_free`) and returns null, or returns the value.
unsafe fn finish<T>(result: Result<*mut T, String>, error: *mut *mut c_char) -> *mut T {
    match result {
        Ok(v) => v,
        Err(e) => {
            if !error.is_null() {
                unsafe { *error = to_c(e) };
            }
            std::ptr::null_mut()
        }
    }
}

/// Connects to the node and reads its chain id. Null on failure.
#[no_mangle]
pub unsafe extern "C" fn gd_account_new(
    rpc_url: *const c_char,
    private_key: *const c_char,
    address: *const c_char,
    error: *mut *mut c_char,
) -> *mut GdAccount {
    let result = (|| unsafe {
        let account = GdAccount::connect(text(rpc_url)?, text(private_key)?, text(address)?)?;
        Ok(Box::into_raw(Box::new(account)))
    })();
    unsafe { finish(result, error) }
}

/// The chain id as a hex felt, freed with `gd_string_free`.
#[no_mangle]
pub unsafe extern "C" fn gd_account_chain_id(account: *const GdAccount) -> *mut c_char {
    to_c(format!("{:#x}", unsafe { &*account }.chain_id))
}

/// Signs and sends the calls as one transaction and waits for it to run (10 s at most). Returns
/// its hash, or null on failure.
#[no_mangle]
pub unsafe extern "C" fn gd_account_execute(
    account: *const GdAccount,
    calls: *const GdCall,
    calls_len: usize,
    error: *mut *mut c_char,
) -> *mut c_char {
    let result = (|| unsafe {
        let mut parsed = Vec::with_capacity(calls_len);
        for i in 0..calls_len {
            let c = &*calls.add(i);
            let mut calldata = Vec::with_capacity(c.calldata_len);
            for j in 0..c.calldata_len {
                calldata.push(text(*c.calldata.add(j))?);
            }
            parsed.push(call(text(c.contract_address)?, text(c.entrypoint)?, &calldata)?);
        }
        let hash = (*account).execute(parsed)?;
        Ok(to_c(format!("{hash:#x}")))
    })();
    unsafe { finish(result, error) }
}

#[no_mangle]
pub unsafe extern "C" fn gd_account_free(account: *mut GdAccount) {
    if !account.is_null() {
        drop(unsafe { Box::from_raw(account) });
    }
}

#[no_mangle]
pub unsafe extern "C" fn gd_string_free(s: *mut c_char) {
    if !s.is_null() {
        drop(unsafe { CString::from_raw(s) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_is_parsed_to_felts_and_a_selector() {
        let c = call("0x10", "transfer", &["0x1", "0xff"]).unwrap();
        assert_eq!(c.to, Felt::from(16));
        assert_eq!(c.selector, get_selector_from_name("transfer").unwrap());
        assert_eq!(c.calldata, vec![Felt::from(1), Felt::from(255)]);
    }

    #[test]
    fn a_transaction_that_reverts_is_an_error_with_its_reason() {
        let hash = Felt::from(0xabc);
        assert_eq!(outcome(hash, &ExecutionResult::Succeeded), Ok(hash));
        let reverted = ExecutionResult::Reverted { reason: "('TooFar')".into() };
        let e = outcome(hash, &reverted).unwrap_err();
        assert!(e.contains("TransactionExecutionError") && e.contains("'TooFar'"), "{e}");
    }

    #[test]
    fn bad_calldata_is_named_in_the_error() {
        assert!(call("0x10", "transfer", &["nope"]).unwrap_err().contains("nope"));
    }

    #[test]
    fn a_bad_private_key_is_not_repeated_in_the_error() {
        let e = GdAccount::connect("http://127.0.0.1:1", "secret-key", "0x1").err().unwrap();
        assert!(e.contains("private key") && !e.contains("secret-key"), "{e}");
    }

    #[test]
    fn a_node_that_is_not_there_is_an_error() {
        let e = GdAccount::connect("http://127.0.0.1:1", "0x1", "0x1").err().unwrap();
        assert!(e.starts_with("Network error"), "{e}");
    }
}
