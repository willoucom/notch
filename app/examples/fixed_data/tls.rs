//! TLS of the local server through Schannel (spec SKL, design D6, D8): a
//! self-signed certificate for `127.0.0.1` whose key is a CNG key named
//! `NotchFixedData-<server PID>`, the server handshake, then records
//! decrypted and encrypted one by one.

use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::sync::Mutex;

use windows::Win32::Foundation::{
    SEC_E_INCOMPLETE_MESSAGE, SEC_E_OK, SEC_I_CONTEXT_EXPIRED, SEC_I_CONTINUE_NEEDED,
};
use windows::Win32::Security::Authentication::Identity::*;
use windows::Win32::Security::Credentials::SecHandle;
use windows::Win32::Security::Cryptography::*;
use windows::core::{HRESULT, HSTRING, PCWSTR, PWSTR, w};

/// The CNG key of the certificate: Schannel uses it from the system's
/// security process, so it cannot be a key held in memory (design D8). The
/// PID keeps two servers at the same time from replacing each other's key,
/// and is how `scripts/measure.ps1` finds the key of a server it killed (D14).
fn key_name() -> String {
    format!("NotchFixedData-{}", std::process::id())
}
/// Read size of the socket.
const CHUNK: usize = 16 * 1024;

fn error(context: &str, code: HRESULT) -> io::Error {
    io::Error::other(format!("{context}: {:#010x}", code.0))
}

/// The certificate, its key and the Schannel credentials made from them.
pub struct Identity {
    provider: NCRYPT_PROV_HANDLE,
    /// `None` once deleted.
    key: Mutex<Option<NCRYPT_KEY_HANDLE>>,
    certificate: *mut CERT_CONTEXT,
    credentials: SecHandle,
}

// SAFETY: CNG, certificate and credential handles can be used from any
// thread; connections only read them.
unsafe impl Send for Identity {}
unsafe impl Sync for Identity {}

impl Identity {
    /// Makes the key (replacing one a killed run left), the certificate and
    /// the server credentials.
    pub fn new() -> io::Result<Self> {
        unsafe {
            let mut provider = NCRYPT_PROV_HANDLE::default();
            NCryptOpenStorageProvider(&mut provider, MS_KEY_STORAGE_PROVIDER, 0).map_err(io::Error::other)?;
            let mut identity = Self {
                provider,
                key: Mutex::new(None),
                certificate: std::ptr::null_mut(),
                credentials: SecHandle::default(),
            };
            let mut handle = NCRYPT_KEY_HANDLE::default();
            let name = HSTRING::from(key_name());
            NCryptCreatePersistedKey(
                provider,
                &mut handle,
                NCRYPT_RSA_ALGORITHM,
                PCWSTR(name.as_ptr()),
                AT_KEYEXCHANGE,
                NCRYPT_OVERWRITE_KEY_FLAG,
            )
            .map_err(io::Error::other)?;
            *identity.key.lock().map_err(|_| io::Error::other("key lock"))? = Some(handle);
            let key = NCRYPT_HANDLE(handle.0);
            NCryptSetProperty(key, NCRYPT_LENGTH_PROPERTY, &2048u32.to_le_bytes(), NCRYPT_FLAGS(0))
                .map_err(io::Error::other)?;
            NCryptSetProperty(key, NCRYPT_KEY_USAGE_PROPERTY, &NCRYPT_ALLOW_ALL_USAGES.to_le_bytes(), NCRYPT_FLAGS(0))
                .map_err(io::Error::other)?;
            NCryptFinalizeKey(handle, NCRYPT_SILENT_FLAG).map_err(io::Error::other)?;

            identity.certificate = self_signed(handle)?;

            let mut certificates = [identity.certificate];
            let credentials = SCH_CREDENTIALS {
                dwVersion: SCH_CREDENTIALS_VERSION,
                cCreds: 1,
                paCred: certificates.as_mut_ptr(),
                dwFlags: SCH_USE_STRONG_CRYPTO.0,
                ..Default::default()
            };
            AcquireCredentialsHandleW(
                PCWSTR::null(),
                UNISP_NAME_W,
                SECPKG_CRED_INBOUND,
                None,
                Some((&credentials as *const SCH_CREDENTIALS).cast()),
                None,
                None,
                &mut identity.credentials,
                None,
            )
            .map_err(io::Error::other)?;
            Ok(identity)
        }
    }

    /// Server side of the TLS handshake on an accepted connection.
    pub fn accept(&self, socket: TcpStream) -> io::Result<Stream> {
        let mut stream = Stream {
            socket,
            context: SecHandle::default(),
            sizes: SecPkgContext_StreamSizes::default(),
            received: Vec::new(),
            plain: Vec::new(),
        };
        let mut started = false;
        loop {
            if stream.received.is_empty() && !stream.fill()? {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            let mut input = [
                buffer(SECBUFFER_TOKEN, &mut stream.received),
                SecBuffer { BufferType: SECBUFFER_EMPTY, ..Default::default() },
            ];
            let input_desc = describe(&mut input);
            let mut output = [SecBuffer { BufferType: SECBUFFER_TOKEN, ..Default::default() }];
            let mut output_desc = describe(&mut output);
            let mut attributes = 0u32;
            let context = std::ptr::addr_of_mut!(stream.context);
            let status = unsafe {
                AcceptSecurityContext(
                    Some(&self.credentials),
                    started.then_some(context.cast_const()),
                    Some(&input_desc),
                    ASC_REQ_ALLOCATE_MEMORY | ASC_REQ_STREAM | ASC_REQ_CONFIDENTIALITY,
                    0,
                    Some(context),
                    Some(&mut output_desc),
                    &mut attributes,
                    None,
                )
            };
            if output[0].cbBuffer > 0 && !output[0].pvBuffer.is_null() {
                let token =
                    unsafe { std::slice::from_raw_parts(output[0].pvBuffer as *const u8, output[0].cbBuffer as usize) };
                let sent = stream.socket.write_all(token);
                unsafe {
                    let _ = FreeContextBuffer(output[0].pvBuffer);
                }
                sent?;
            }
            if status == SEC_E_INCOMPLETE_MESSAGE {
                if !stream.fill()? {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
                continue;
            }
            if status != SEC_E_OK && status != SEC_I_CONTINUE_NEEDED {
                return Err(error("AcceptSecurityContext", status));
            }
            started = true;
            keep_extra(&mut stream.received, &input[1]);
            if status == SEC_E_OK {
                unsafe {
                    QueryContextAttributesW(
                        &stream.context,
                        SECPKG_ATTR_STREAM_SIZES,
                        (&mut stream.sizes as *mut SecPkgContext_StreamSizes).cast(),
                    )
                    .map_err(io::Error::other)?;
                }
                return Ok(stream);
            }
        }
    }
}

impl Identity {
    /// Deletes the key, so that nothing is left on the computer (design D8).
    /// Connections already open keep working; new handshakes fail.
    pub fn delete_key(&self) {
        let Ok(mut key) = self.key.lock() else { return };
        if let Some(handle) = key.take() {
            unsafe {
                // Frees the handle as well.
                let _ = NCryptDeleteKey(handle, NCRYPT_SILENT_FLAG.0);
            }
        }
    }
}

impl Drop for Identity {
    fn drop(&mut self) {
        self.delete_key();
        unsafe {
            let _ = FreeCredentialsHandle(&self.credentials);
            if !self.certificate.is_null() {
                let _ = CertFreeCertificateContext(Some(self.certificate));
            }
            let _ = NCryptFreeObject(NCRYPT_HANDLE(self.provider.0));
        }
    }
}

/// Self-signed certificate `CN=127.0.0.1` for the key, valid one year from now.
unsafe fn self_signed(key: NCRYPT_KEY_HANDLE) -> io::Result<*mut CERT_CONTEXT> {
    unsafe {
        let mut size = 0u32;
        CertStrToNameW(X509_ASN_ENCODING, w!("CN=127.0.0.1"), CERT_X500_NAME_STR, None, None, &mut size, None)
            .map_err(io::Error::other)?;
        let mut name = vec![0u8; size as usize];
        CertStrToNameW(
            X509_ASN_ENCODING,
            w!("CN=127.0.0.1"),
            CERT_X500_NAME_STR,
            None,
            Some(name.as_mut_ptr()),
            &mut size,
            None,
        )
        .map_err(io::Error::other)?;
        let blob = CRYPT_INTEGER_BLOB { cbData: size, pbData: name.as_mut_ptr() };
        let mut container: Vec<u16> = key_name().encode_utf16().chain([0]).collect();
        let mut provider: Vec<u16> = "Microsoft Software Key Storage Provider\0".encode_utf16().collect();
        let info = CRYPT_KEY_PROV_INFO {
            pwszContainerName: PWSTR(container.as_mut_ptr()),
            pwszProvName: PWSTR(provider.as_mut_ptr()),
            dwKeySpec: AT_KEYEXCHANGE.0,
            ..Default::default()
        };
        let certificate = CertCreateSelfSignCertificate(
            Some(HCRYPTPROV_OR_NCRYPT_KEY_HANDLE(key.0)),
            &blob,
            CERT_CREATE_SELFSIGN_FLAGS(0),
            Some(&info),
            None,
            None,
            None,
            None,
        );
        if certificate.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(certificate)
    }
}

/// A TLS connection: plaintext in and out.
pub struct Stream {
    socket: TcpStream,
    context: SecHandle,
    sizes: SecPkgContext_StreamSizes,
    /// Encrypted bytes received and not decrypted yet.
    received: Vec<u8>,
    /// Decrypted bytes not read yet.
    plain: Vec<u8>,
}

impl Stream {
    /// Reads more encrypted bytes; false at the end of the connection.
    fn fill(&mut self) -> io::Result<bool> {
        let mut chunk = [0u8; CHUNK];
        let read = self.socket.read(&mut chunk)?;
        self.received.extend_from_slice(&chunk[..read]);
        Ok(read > 0)
    }
}

impl Read for Stream {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        while self.plain.is_empty() {
            if self.received.is_empty() && !self.fill()? {
                return Ok(0);
            }
            let mut buffers = [
                buffer(SECBUFFER_DATA, &mut self.received),
                SecBuffer::default(),
                SecBuffer::default(),
                SecBuffer::default(),
            ];
            let desc = describe(&mut buffers);
            let status = unsafe { DecryptMessage(&self.context, &desc, 0, None) };
            if status == SEC_E_INCOMPLETE_MESSAGE {
                if !self.fill()? {
                    return Ok(0);
                }
                continue;
            }
            if status == SEC_I_CONTEXT_EXPIRED {
                return Ok(0);
            }
            if status != SEC_E_OK {
                return Err(error("DecryptMessage", status));
            }
            // Decrypted in place: copied out before the extra bytes move.
            for buffer in &buffers {
                if buffer.BufferType == SECBUFFER_DATA && buffer.cbBuffer > 0 {
                    let data =
                        unsafe { std::slice::from_raw_parts(buffer.pvBuffer as *const u8, buffer.cbBuffer as usize) };
                    self.plain.extend_from_slice(data);
                }
            }
            match buffers.iter().find(|buffer| buffer.BufferType == SECBUFFER_EXTRA) {
                Some(extra) => keep_extra(&mut self.received, extra),
                None => self.received.clear(),
            }
        }
        let count = out.len().min(self.plain.len());
        out[..count].copy_from_slice(&self.plain[..count]);
        self.plain.drain(..count);
        Ok(count)
    }
}

impl Write for Stream {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let header = self.sizes.cbHeader as usize;
        let trailer = self.sizes.cbTrailer as usize;
        let count = data.len().min(self.sizes.cbMaximumMessage as usize);
        let mut record = vec![0u8; header + count + trailer];
        record[header..header + count].copy_from_slice(&data[..count]);
        let base = record.as_mut_ptr();
        let mut buffers = unsafe {
            [
                SecBuffer { cbBuffer: header as u32, BufferType: SECBUFFER_STREAM_HEADER, pvBuffer: base.cast() },
                SecBuffer { cbBuffer: count as u32, BufferType: SECBUFFER_DATA, pvBuffer: base.add(header).cast() },
                SecBuffer {
                    cbBuffer: trailer as u32,
                    BufferType: SECBUFFER_STREAM_TRAILER,
                    pvBuffer: base.add(header + count).cast(),
                },
                SecBuffer::default(),
            ]
        };
        let desc = describe(&mut buffers);
        let status = unsafe { EncryptMessage(&self.context, 0, &desc, 0) };
        if status != SEC_E_OK {
            return Err(error("EncryptMessage", status));
        }
        let length = (buffers[0].cbBuffer + buffers[1].cbBuffer + buffers[2].cbBuffer) as usize;
        self.socket.write_all(&record[..length])?;
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.socket.flush()
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteSecurityContext(&self.context);
        }
    }
}

fn buffer(kind: u32, bytes: &mut [u8]) -> SecBuffer {
    SecBuffer { cbBuffer: bytes.len() as u32, BufferType: kind, pvBuffer: bytes.as_mut_ptr().cast() }
}

fn describe(buffers: &mut [SecBuffer]) -> SecBufferDesc {
    SecBufferDesc { ulVersion: SECBUFFER_VERSION, cBuffers: buffers.len() as u32, pBuffers: buffers.as_mut_ptr() }
}

/// Keeps the last `extra.cbBuffer` bytes Schannel did not use, or nothing.
fn keep_extra(received: &mut Vec<u8>, extra: &SecBuffer) {
    if extra.BufferType == SECBUFFER_EXTRA && extra.cbBuffer > 0 {
        let keep = extra.cbBuffer as usize;
        received.drain(..received.len() - keep);
    } else {
        received.clear();
    }
}
