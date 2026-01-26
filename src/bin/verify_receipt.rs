use anyhow::{Context, Result};
use base64::Engine;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};

fn main() -> Result<()> {
    let mut receipt_b64: Option<String> = None;
    let mut sig_b64: Option<String> = None;
    let mut pub_b64: Option<String> = None;

    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--receipt-b64" => receipt_b64 = args.next(),
            "--sig-b64" => sig_b64 = args.next(),
            "--pub-b64" => pub_b64 = args.next(),
            _ => {}
        }
    }

    let receipt_b64 = receipt_b64.context("missing --receipt-b64")?;
    let sig_b64 = sig_b64.context("missing --sig-b64")?;
    let pub_b64 = pub_b64.context("missing --pub-b64")?;

    let b64 = base64::engine::general_purpose::STANDARD;

    let receipt = b64
        .decode(receipt_b64.as_bytes())
        .context("decode receipt b64")?;
    let sig_bytes = b64.decode(sig_b64.as_bytes()).context("decode sig b64")?;
    let pub_bytes = b64.decode(pub_b64.as_bytes()).context("decode pub b64")?;

    if pub_bytes.len() != 32 {
        anyhow::bail!("public key must be 32 bytes");
    }
    let vk = VerifyingKey::from_bytes(pub_bytes.as_slice().try_into().unwrap())
        .context("verifying key")?;
    let sig = Signature::from_slice(&sig_bytes).context("signature from bytes")?;

    vk.verify(&receipt, &sig).context("verify")?;
    println!("OK");
    Ok(())
}
