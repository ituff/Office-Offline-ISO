//! Debug helper: prints each step of the Authenticode signer lookup.
//!   cargo run -p officeiso-builder --example dump-signer -- <exe>

use windows::Win32::Security::Cryptography::*;

fn main() {
    let path = std::env::args().nth(1).expect("path");
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut store = HCERTSTORE::default();
        let mut message: *mut core::ffi::c_void = std::ptr::null_mut();
        let result = CryptQueryObject(
            CERT_QUERY_OBJECT_FILE,
            wide.as_ptr() as *const core::ffi::c_void,
            CERT_QUERY_CONTENT_FLAG_PKCS7_SIGNED_EMBED,
            CERT_QUERY_FORMAT_FLAG_BINARY,
            0,
            None,
            None,
            None,
            Some(&mut store),
            Some(&mut message),
            None,
        );
        println!("CryptQueryObject: {result:?} store={store:?} msg={message:?}");
        if result.is_err() {
            return;
        }
        let mut size = 0u32;
        let _ = CryptMsgGetParam(message, CMSG_SIGNER_INFO_PARAM, 0, None, &mut size);
        let mut buffer = vec![0u8; size as usize];
        let get = CryptMsgGetParam(
            message,
            CMSG_SIGNER_INFO_PARAM,
            0,
            Some(buffer.as_mut_ptr() as *mut core::ffi::c_void),
            &mut size,
        );
        println!("CryptMsgGetParam: {get:?} size={size}");
        if get.is_err() {
            return;
        }
        let signer = &*(buffer.as_ptr() as *const CMSG_SIGNER_INFO);
        println!("signer serial len={}", signer.SerialNumber.cbData);
        // Enumerate the store the embedded signature brought along and
        // prefer a Microsoft subject (the ODT is signed by Microsoft).
        let mut best: Option<String> = None;
        let mut cert = CertEnumCertificatesInStore(store, None);
        let mut count = 0;
        while !cert.is_null() {
            count += 1;
            let mut name_buffer = [0u16; 256];
            let len = CertGetNameStringW(
                cert,
                CERT_NAME_SIMPLE_DISPLAY_TYPE,
                0,
                None,
                Some(&mut name_buffer),
            );
            let name = String::from_utf16_lossy(&name_buffer[..(len.saturating_sub(1)) as usize]);
            println!("cert subject: {name}");
            if best.is_none() || name.to_ascii_lowercase().contains("microsoft") {
                best = Some(name);
            }
            cert = CertEnumCertificatesInStore(store, Some(cert));
        }
        println!("certs={count} chosen: {best:?}");
        let _ = CryptMsgClose(Some(message));
        let _ = CertCloseStore(Some(store), 0);
    }
}
