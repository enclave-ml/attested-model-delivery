"""Starts the server over HTTPS. Configuration is by environment variable; see README.md."""

import logging
import os
import sys
from pathlib import Path

import uvicorn
from avf_attestation import Policy, load_root

from .app import create_app
from .package import load_package, load_signing_key
from .verifiers import AvfVerifier


def required(name: str) -> str:
    value = os.environ.get(name)
    if not value:
        sys.exit(f"Set {name} (see README.md)")
    return value


def main() -> None:
    logging.basicConfig(level=logging.INFO, format="%(asctime)s %(name)s %(message)s")
    try:
        signing_key = load_signing_key(required("DELIVERY_SIGNING_KEY"))
        package = load_package(required("DELIVERY_PACKAGE"), signing_key)
        roots = {load_root(Path(p).read_bytes()) for p in required("DELIVERY_AVF_ROOTS").split(":")}
        policy = Policy.load(required("DELIVERY_POLICY"))
    except (OSError, ValueError) as error:
        sys.exit(f"Configuration error: {error}")

    logger = logging.getLogger("model_delivery_server")
    if not policy.require_secure_vm:
        logger.warning("DEVELOPMENT POLICY: require_secure_vm is false, so keys are released to "
                       "debuggable VMs, whose memory the device owner can read")
    debug_errors = os.environ.get("DELIVERY_DEBUG_ERRORS") == "1"
    if debug_errors:
        logger.warning("403 responses name the failed check")
    evidence_dir = os.environ.get("DELIVERY_SAVE_EVIDENCE")
    if evidence_dir:
        Path(evidence_dir).mkdir(parents=True, exist_ok=True)
        logger.warning("Saving every evidence received to %s", evidence_dir)
    app = create_app(package, signing_key, [AvfVerifier(roots, policy)], debug_errors,
                     Path(evidence_dir) if evidence_dir else None)
    uvicorn.run(app,
                host=os.environ.get("DELIVERY_HOST", "127.0.0.1"),
                port=int(os.environ.get("DELIVERY_PORT", "8443")),
                ssl_certfile=required("DELIVERY_TLS_CERT"),
                ssl_keyfile=required("DELIVERY_TLS_KEY"))


if __name__ == "__main__":
    main()
