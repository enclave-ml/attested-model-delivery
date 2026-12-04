"""python -m model_delivery package MODEL OUT_DIR --model-id NAME --version N --signing-key KEY"""

import argparse
import sys
from pathlib import Path

from cryptography.hazmat.primitives import serialization

from .package import already_packaged, package_model


def main() -> None:
    parser = argparse.ArgumentParser(prog="python -m model_delivery")
    commands = parser.add_subparsers(dest="command", required=True)
    package = commands.add_parser("package", help="encrypt a model and sign its manifest")
    package.add_argument("model", help="plaintext model file")
    package.add_argument("out_dir", help="directory for model.enc, manifest.cose, content.key; "
                         "left as is if it already holds this model and version")
    package.add_argument("--model-id", required=True)
    package.add_argument("--version", type=int, required=True,
                         help="increase for every new package of the model")
    package.add_argument("--signing-key", required=True, help="owner's P-256 key (PEM)")
    args = parser.parse_args()
    if not args.model:
        sys.exit("Give the model file to package")
    if not Path(args.model).is_file():
        sys.exit(f"Not a file: {args.model}")
    if not args.model_id:
        sys.exit("Give the model an ID with --model-id")

    key = serialization.load_pem_private_key(Path(args.signing_key).read_bytes(), password=None)
    try:
        if already_packaged(args.model, args.out_dir, args.model_id, args.version, key.public_key()):
            print(f"Already packaged: {args.model_id} version {args.version}")
            return
    except ValueError as error:
        sys.exit(str(error))
    result = package_model(args.model, args.out_dir, args.model_id, args.version, key)
    m = result.manifest
    print(f"{m.model_id} version {m.version}: {m.size} bytes in {m.chunk_count} segments")
    print(f"sha256 {m.sha256.hex()}")


if __name__ == "__main__":
    main()
