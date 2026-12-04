# Test keys and certificates

Creates the keys for testing: a private CA, the server's TLS certificate, and
the model owner's signing key. Needs `openssl`.

```bash
./ca/generate.sh
```

The certificate is for `127.0.0.1`, which a phone on USB reaches with
`adb reverse`. For a server on the local network, set its address:
`SERVER_IP=192.168.1.20 ./ca/generate.sh`.

The keys go to `ca/out/`. It holds private keys, so never commit it. Add
Google's AVF root certificate there yourself, as `google_root_ca.pem`.

Running it again keeps the CA and the owner key and makes a new server
certificate, so the app needs no rebuild. Rebuild the app after `--force-ca`
(new CA) or after deleting `model_signing.key` (new owner key).

## Files

| File | What | Secret |
| --- | --- | --- |
| `ca.crt` | CA the app pins | No |
| `ca.key` | Signs server certificates | Yes |
| `server.crt`, `server.key` | Server TLS certificate and key. The key is readable by all, for Docker | Key: yes |
| `model_signing.key` | Owner key that signs the model and key releases | Yes |
| `model_signing.pub` | Its public key, copied into the app as `owner.pub` | No |
| `google_root_ca.pem` | Google's AVF root certificate, added by you | No |

## Options

| Variable | Default | Meaning |
| --- | --- | --- |
| `SERVER_IP` | `127.0.0.1` | Address in the certificate |
| `SERVER_DNS` | `localhost` | Name in the certificate |
| `CA_DAYS`, `SERVER_DAYS` | `365`, `90` | Days the certificates are valid |
| `OUT_DIR` | `ca/out` | Output folder |
