use std::{
    io,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};

// Windows binds the ciphertext to the current user's sign-in credentials.
pub fn protect(bytes: &[u8], encrypt: bool) -> io::Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(bytes.len()).map_err(io::Error::other)?,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe {
        let ok = if encrypt {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        let result = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData.cast());
        Ok(result)
    }
}
pub const DOMAINS: &[&str] = &[
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "adnxs.com",
    "adsrvr.org",
    "adform.net",
    "criteo.com",
    "criteo.net",
    "taboola.com",
    "outbrain.com",
    "scorecardresearch.com",
    "google-analytics.com",
    "hotjar.com",
    "clarity.ms",
    "ads.yahoo.com",
];
pub fn blocked(uri: &str) -> bool {
    let Ok(url) = url::Url::parse(uri) else {
        return false;
    };
    let host = url.host_str().unwrap_or("").trim_end_matches('.');
    DOMAINS
        .iter()
        .any(|d| host == *d || host.strip_suffix(d).is_some_and(|s| s.ends_with('.')))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn domain_boundaries() {
        assert!(blocked("https://a.doubleclick.net/ad"));
        assert!(!blocked("https://notdoubleclick.net/"));
        assert!(!blocked("https://example.com/doubleclick.net"));
    }
    #[test]
    fn user_encryption() {
        let mut data = protect(b"local test", true).unwrap();
        assert!(!data.windows(10).any(|s| s == b"local test"));
        assert_eq!(protect(&data, false).unwrap(), b"local test");
        let end = data.len() - 1;
        data[end] ^= 1;
        assert!(protect(&data, false).is_err());
    }
}
