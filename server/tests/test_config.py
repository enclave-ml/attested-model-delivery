"""Tests for loading packages and policies."""

import json
from pathlib import Path

import pytest
from avf_attestation import Policy, VmComponent
from avf_attestation.policy import add_build
from cryptography.hazmat.primitives.asymmetric import ec

from model_delivery_server.package import load_package


def test_shipped_policy_loads_once_a_build_is_added():
    policy = json.loads((Path(__file__).parents[1] / "config" / "policy.json").read_text())
    add_build(policy, VmComponent("apk:io.github.enclaveml.pvmapp", 1, b"\1" * 32, b"\2" * 64))
    assert Policy.from_json(policy).approved_vms


def test_package_must_be_signed_by_the_configured_key(package, tmp_path):
    with pytest.raises(Exception):
        load_package(tmp_path / "package", ec.generate_private_key(ec.SECP256R1()))


def test_truncated_ciphertext_is_refused(package, signing_key, tmp_path):
    path = tmp_path / "package" / "model.enc"
    path.write_bytes(path.read_bytes()[:-1])
    with pytest.raises(ValueError, match="size"):
        load_package(tmp_path / "package", signing_key)
