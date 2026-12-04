#!/usr/bin/env bash
# Generates a private test CA, a server certificate and the owner's signing key.
# The defaults suit a phone on USB with adb reverse. Output goes to ./out
# (git-ignored).
#
# Usage:
#   ./generate.sh                         # CA + server cert for the defaults
#   SERVER_IP=192.168.1.20 ./generate.sh  # a server on the local network
#   ./generate.sh --force-ca              # also regenerate the CA
#
# Environment overrides: SERVER_IP, SERVER_DNS, OUT_DIR, CA_DAYS, SERVER_DAYS.
set -euo pipefail

SERVER_IP="${SERVER_IP:-127.0.0.1}"
SERVER_DNS="${SERVER_DNS:-localhost}"
SUBJECT_BASE="${SUBJECT_BASE:-/C=ES/O=PVM Prototype}"
CA_DAYS="${CA_DAYS:-365}"
SERVER_DAYS="${SERVER_DAYS:-90}"
OUT_DIR="${OUT_DIR:-$(cd "$(dirname "$0")" && pwd)/out}"

FORCE_CA=0
[[ "${1:-}" == "--force-ca" ]] && FORCE_CA=1

umask 077
mkdir -p "$OUT_DIR"
cd "$OUT_DIR"

if [[ $FORCE_CA -eq 1 || ! -f ca.key || ! -f ca.crt ]]; then
  echo "Creating CA..."
  openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out ca.key
  openssl req -new -key ca.key -subj "$SUBJECT_BASE/CN=PVM Prototype Test CA" \
    -out ca.csr
  cat > ca.ext <<EOF
basicConstraints=critical,CA:TRUE,pathlen:0
keyUsage=critical,keyCertSign,cRLSign
subjectKeyIdentifier=hash
EOF
  openssl x509 -req -in ca.csr -signkey ca.key -sha256 -days "$CA_DAYS" \
    -extfile ca.ext -out ca.crt
  rm -f ca.csr ca.ext
else
  echo "Reusing existing CA (use --force-ca to regenerate)."
fi

echo "Creating server certificate for $SERVER_DNS / $SERVER_IP..."
openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out server.key
openssl req -new -key server.key -subj "$SUBJECT_BASE/CN=$SERVER_DNS" \
  -out server.csr
cat > server.ext <<EOF
basicConstraints=critical,CA:FALSE
keyUsage=critical,digitalSignature
extendedKeyUsage=serverAuth
subjectAltName=DNS:$SERVER_DNS,IP:$SERVER_IP
EOF
openssl x509 -req -in server.csr -CA ca.crt -CAkey ca.key -CAcreateserial \
  -sha256 -days "$SERVER_DAYS" -extfile server.ext -out server.crt
rm -f server.csr server.ext ca.srl

openssl verify -CAfile ca.crt server.crt
openssl x509 -in server.crt -noout -subject -ext subjectAltName -dates

# Owner key that signs model manifests and key releases. Its public half goes into
# the app, so it is only created once (delete it to rotate).
if [[ ! -f model_signing.key ]]; then
  echo "Creating model signing key..."
  openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out model_signing.key
  openssl pkey -in model_signing.key -pubout -out model_signing.pub
fi
chmod 644 model_signing.key model_signing.pub

# The server key is world-readable so the non-root container user can read it
# through the bind mount. Acceptable for a throwaway test key only.
chmod 600 ca.key
chmod 644 ca.crt server.crt server.key
chmod 755 .
echo
echo "Done. Files in $OUT_DIR:"
echo "  ca.crt      public; the app pins it for the server"
echo "  server.crt  server certificate"
echo "  server.key  server private key (test only; world-readable for Docker)"
echo "  ca.key      CA private key (keep offline)"
echo "  model_signing.key      owner key that signs manifests and key releases (test only)"
echo "  model_signing.pub      its public key (PEM), the app's assets/owner.pub"
