"""The HTTP API. See docs/server-api.md."""

import base64
import binascii
import hashlib
import json
import logging
import secrets
from dataclasses import dataclass
from datetime import datetime, timedelta, timezone
from pathlib import Path

from cryptography.hazmat.primitives.asymmetric import ec
from fastapi import FastAPI, HTTPException, Request, Response
from fastapi.responses import FileResponse
from fastapi.concurrency import run_in_threadpool
from model_delivery import seal
from pydantic import BaseModel

from .package import LoadedPackage
from .verifiers import EvidenceRejected, Verifier

SESSION_LIFETIME = timedelta(seconds=120)
MAX_OPEN_SESSIONS = 1024
COSE_SIGN1 = 'application/cose; cose-type="cose-sign1"'

logger = logging.getLogger("model_delivery_server")


class ChallengeRequest(BaseModel):
    model_id: str
    version: int


class AttestRequest(BaseModel):
    session_id: str
    evidence: dict
    ephemeral_public_key: str  # base64, 65-byte uncompressed P-256 point


@dataclass
class Session:
    nonce: bytes
    expires_at: datetime


def bound_challenge(nonce: bytes, public_key: bytes) -> bytes:
    """C = SHA-256(N || e_pub), what the TEE attests."""
    return hashlib.sha256(nonce + public_key).digest()


def save_evidence(directory: Path, evidence: dict, challenge: bytes) -> Path:
    """Writes evidence and its challenge for `python -m avf_attestation verify`; returns the evidence file."""
    name = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S") + "-" + secrets.token_hex(3)
    path = directory / f"{name}.json"
    path.write_text(json.dumps(evidence, indent=2) + "\n")
    (directory / f"{name}.challenge").write_text(challenge.hex() + "\n")
    return path


def create_app(package: LoadedPackage, signing_key: ec.EllipticCurvePrivateKey,
               verifiers: list[Verifier], debug_errors: bool = False,
               evidence_dir: Path | None = None) -> FastAPI:
    """`debug_errors` puts the failed check in 403 responses, and `evidence_dir` keeps every
    evidence received. Both are for development only."""
    if not verifiers:
        raise ValueError("at least one verifier is required")
    by_format = {v.format: v for v in verifiers}
    sessions: dict[str, Session] = {}
    app = FastAPI(title="model-delivery-server")

    @app.get("/health")
    async def health():
        return {"status": "ok"}

    @app.get("/manifest")
    async def manifest():
        return Response(package.signed_manifest, media_type=COSE_SIGN1)

    @app.get("/model")
    async def model():
        return FileResponse(package.ciphertext_path, media_type="application/octet-stream")

    @app.post("/challenge")
    async def challenge(body: ChallengeRequest):
        m = package.manifest
        if (body.model_id, body.version) != (m.model_id, m.version):
            raise HTTPException(404, f"{body.model_id} version {body.version} is not available")
        now = datetime.now(timezone.utc)
        for expired in [k for k, s in sessions.items() if s.expires_at < now]:
            del sessions[expired]
        if len(sessions) >= MAX_OPEN_SESSIONS:
            raise HTTPException(503, "too many open sessions; retry later")
        session_id = secrets.token_urlsafe(24)
        sessions[session_id] = Session(secrets.token_bytes(32), now + SESSION_LIFETIME)
        return {
            "session_id": session_id,
            "nonce": base64.b64encode(sessions[session_id].nonce).decode(),
            "expires_at": sessions[session_id].expires_at.isoformat(timespec="seconds"),
        }

    @app.post("/attest")
    async def attest(body: AttestRequest, request: Request):
        # Consume the session first, so a nonce is never used twice.
        session = sessions.pop(body.session_id, None)
        if session is None or session.expires_at < datetime.now(timezone.utc):
            raise HTTPException(403, "session is unknown, expired or already used")
        verifier = by_format.get(body.evidence.get("format"))
        if verifier is None:
            raise HTTPException(400, f"unsupported evidence format {body.evidence.get('format')!r}")
        try:
            public_key = base64.b64decode(body.ephemeral_public_key, validate=True)
        except binascii.Error:
            raise HTTPException(400, "ephemeral_public_key is not valid base64")

        challenge = bound_challenge(session.nonce, public_key)
        if evidence_dir is not None:
            logger.info("Saved evidence to %s", save_evidence(evidence_dir, body.evidence, challenge))
        try:
            # Certificate checks are CPU work; keep them off the event loop.
            await run_in_threadpool(verifier.verify, body.evidence, challenge)
        except EvidenceRejected as error:
            logger.warning("Attestation from %s rejected: %s", request.client.host if request.client else "?", error)
            raise HTTPException(403, f"attestation failed: {error}" if debug_errors else "attestation failed")

        try:
            release = seal(package.content_key, package.digest, public_key, signing_key)
        except ValueError:
            raise HTTPException(400, "ephemeral_public_key is not a P-256 point")
        logger.info("Key released for %s version %d", package.manifest.model_id, package.manifest.version)
        return {"verified": True, "release": base64.b64encode(release).decode()}

    app.state.sessions = sessions
    return app
