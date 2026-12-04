"""Evidence verifiers, one per evidence format."""

import base64
import binascii
from typing import Protocol

from avf_attestation import AttestationError, Policy, verify


class EvidenceRejected(Exception):
    """The evidence failed a check. The message names it."""


class Verifier(Protocol):
    format: str

    def verify(self, evidence: dict, challenge: bytes) -> None:
        """Raises EvidenceRejected unless `evidence` is acceptable and attests `challenge`."""


class AvfVerifier:
    """`avf-x509`: an AVF certificate chain, checked with avf-attestation."""

    format = "avf-x509"

    def __init__(self, roots: set[bytes], policy: Policy):
        if not roots:
            raise ValueError("at least one trusted AVF root is required")
        self.roots = roots
        self.policy = policy

    def verify(self, evidence: dict, challenge: bytes) -> None:
        certificates = evidence.get("certificates")
        if not isinstance(certificates, list) or not all(isinstance(c, str) for c in certificates):
            raise EvidenceRejected("certificates must be a list of base64 strings")
        try:
            chain = [base64.b64decode(c, validate=True) for c in certificates]
        except binascii.Error:
            raise EvidenceRejected("certificates are not valid base64")
        try:
            verify(chain, challenge, self.roots, self.policy)
        except AttestationError as error:
            raise EvidenceRejected(str(error)) from error
