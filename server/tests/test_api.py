"""Tests for the HTTP API, from challenge to key release."""

import base64
import hashlib
import json

from model_delivery import Decryptor, Manifest, digest, open_release

from model_delivery_server import app as app_module

from .conftest import MODEL, Tee, open_session


def private_bytes(tee: Tee) -> bytes:
    return tee.private_key.private_numbers().private_value.to_bytes(32, "big")


def test_full_delivery(client, signing_key):
    signed_manifest = client.get("/manifest").content
    manifest = Manifest.verify(signing_key.public_key(), signed_manifest)
    ciphertext = client.get("/model").content
    assert len(ciphertext) == manifest.ciphertext_size

    session_id, nonce = open_session(client)
    tee = Tee(nonce)
    response = client.post("/attest", json=tee.request(session_id))
    assert response.status_code == 200

    release = base64.b64decode(response.json()["release"])
    content_key = open_release(release, signing_key.public_key(), digest(signed_manifest),
                               private_bytes(tee), tee.public_key)
    plaintext = Decryptor(content_key, manifest).decrypt_all(ciphertext)
    assert hashlib.sha256(plaintext).digest() == manifest.sha256


def test_model_supports_range(client):
    whole = client.get("/model").content
    assert client.get("/model", headers={"Range": "bytes=100-"}).content == whole[100:]


def test_session_is_single_use(client):
    session_id, nonce = open_session(client)
    tee = Tee(nonce)
    assert client.post("/attest", json=tee.request(session_id)).status_code == 200
    assert client.post("/attest", json=tee.request(session_id)).status_code == 403


def test_evidence_for_another_nonce(client):
    session_id, _ = open_session(client)
    assert client.post("/attest", json=Tee(b"\x00" * 32).request(session_id)).status_code == 403


def test_failed_check_is_generic_unless_debugging(make_client):
    for debug, detail in [(False, "attestation failed"),
                          (True, "attestation failed: VM is not reported as secure")]:
        client = make_client(debug_errors=debug)
        session_id, nonce = open_session(client)
        response = client.post("/attest", json=Tee(nonce, secure=False).request(session_id))
        assert (response.status_code, response.json()["detail"]) == (403, detail)


def test_rejected_evidence_is_saved_when_asked(make_client, tmp_path):
    client = make_client(evidence_dir=tmp_path)
    session_id, nonce = open_session(client)
    request = Tee(nonce, secure=False).request(session_id)
    assert client.post("/attest", json=request).status_code == 403
    [saved] = tmp_path.glob("*.json")
    assert json.loads(saved.read_text()) == request["evidence"]
    public_key = base64.b64decode(request["ephemeral_public_key"])
    challenge = app_module.bound_challenge(nonce, public_key)
    assert saved.with_suffix(".challenge").read_text().strip() == challenge.hex()


def test_unknown_evidence_format(client):
    session_id, nonce = open_session(client)
    body = Tee(nonce).request(session_id)
    body["evidence"]["format"] = "cca-token"
    assert client.post("/attest", json=body).status_code == 400


def test_bad_public_key(client):
    session_id, nonce = open_session(client)
    body = Tee(nonce).request(session_id)
    body["ephemeral_public_key"] = "not*base64"
    assert client.post("/attest", json=body).status_code == 400


def test_challenge_for_another_model(client):
    assert client.post("/challenge", json={**MODEL, "version": 2}).status_code == 404


def test_open_sessions_are_limited(client, monkeypatch):
    monkeypatch.setattr(app_module, "MAX_OPEN_SESSIONS", 2)
    open_session(client)
    open_session(client)
    assert client.post("/challenge", json=MODEL).status_code == 503
