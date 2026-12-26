#!/usr/bin/env python3
"""Generate and cryptographically verify a Sparkle 2.0 appcast.xml for Tonus.

Parses `sign_update` output (`sparkle:edSignature="..." length="..."`), verifies
that the byte length matches the archive file and that the Ed25519 signature is
valid over the exact archive bytes under `SUPublicEDKey`, and writes `appcast.xml`
atomically only after verification passes.
"""
from __future__ import annotations

import argparse
import base64
from email.utils import format_datetime
from datetime import datetime, timezone
import os
from pathlib import Path
import plistlib
import re
import subprocess
import sys
import tempfile
from xml.etree import ElementTree as ET

SPARKLE_NS = "http://www.andymatuschak.org/xml-namespaces/sparkle"
ED25519_SPKI_PREFIX = bytes.fromhex("302a300506032b6570032100")


def parse_sign_update_output(text: str) -> tuple[str, int]:
    sig_m = re.search(r'sparkle:edSignature="([^"]+)"', text)
    len_m = re.search(r'length="(\d+)"', text)
    if not sig_m or not len_m:
        raise ValueError("Could not parse sparkle:edSignature and length from signature metadata")
    return sig_m.group(1).strip(), int(len_m.group(1))


def load_public_key_b64(public_key_arg: str | None, plist_path: Path | None) -> str:
    if public_key_arg:
        return public_key_arg.strip()
    if plist_path and plist_path.is_file():
        data = plistlib.loads(plist_path.read_bytes())
        val = str(data.get("SUPublicEDKey", "")).strip()
        if val:
            return val
    raise ValueError("Missing SUPublicEDKey (pass --public-key or --info-plist)")


def verify_ed25519_signature(archive_path: Path, sig_b64: str, pubkey_b64: str) -> None:
    try:
        raw_sig = base64.b64decode(sig_b64, validate=True)
        raw_pub = base64.b64decode(pubkey_b64, validate=True)
    except Exception as exc:
        raise ValueError(f"Invalid base64 in signature or public key: {exc}") from exc

    if len(raw_pub) != 32:
        raise ValueError(f"Expected 32-byte Ed25519 public key, got {len(raw_pub)} bytes")
    if len(raw_sig) != 64:
        raise ValueError(f"Expected 64-byte Ed25519 signature, got {len(raw_sig)} bytes")

    try:
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
        from cryptography.exceptions import InvalidSignature
    except ImportError:
        # Pure stdlib + openssl fallback when python cryptography is unavailable.
        with tempfile.TemporaryDirectory() as td:
            pub_pem = Path(td) / "pub.der"
            sig_bin = Path(td) / "sig.bin"
            pub_pem.write_bytes(ED25519_SPKI_PREFIX + raw_pub)
            sig_bin.write_bytes(raw_sig)
            res = subprocess.run(
                [
                    "openssl", "pkeyutl", "-verify",
                    "-pubin", "-keyform", "DER", "-inkey", str(pub_pem),
                    "-rawin", "-in", str(archive_path),
                    "-sigfile", str(sig_bin),
                ],
                capture_output=True,
                text=True,
            )
            if res.returncode != 0:
                raise ValueError(f"Ed25519 signature verification failed: {(res.stderr or res.stdout).strip()}")
        return

    pub = Ed25519PublicKey.from_public_bytes(raw_pub)
    try:
        pub.verify(raw_sig, archive_path.read_bytes())
    except InvalidSignature as exc:
        raise ValueError("Ed25519 signature verification failed (archive or signature tampered)") from exc


def build_appcast_xml(
    *,
    repo: str,
    version: str,
    build_number: str,
    archive_name: str,
    length: int,
    ed_signature: str,
    pub_date: str | None = None,
) -> bytes:
    ET.register_namespace("sparkle", SPARKLE_NS)
    tag = f"v{version.lstrip('v')}"
    release_url = f"https://github.com/{repo}/releases/tag/{tag}"
    download_url = f"https://github.com/{repo}/releases/download/{tag}/{archive_name}"
    published = pub_date or format_datetime(datetime.now(timezone.utc), usegmt=True)

    rss = ET.Element("rss", {"version": "2.0"})
    channel = ET.SubElement(rss, "channel")
    ET.SubElement(channel, "title").text = "Tonus updates"
    ET.SubElement(channel, "link").text = f"https://github.com/{repo}/releases"
    ET.SubElement(channel, "description").text = "The latest Tonus release."

    item = ET.SubElement(channel, "item")
    ET.SubElement(item, "title").text = f"Tonus {version.lstrip('v')}"
    ET.SubElement(item, "link").text = release_url
    ET.SubElement(item, "pubDate").text = published
    ET.SubElement(item, f"{{{SPARKLE_NS}}}version").text = str(build_number)
    ET.SubElement(item, f"{{{SPARKLE_NS}}}shortVersionString").text = version.lstrip("v")
    ET.SubElement(item, f"{{{SPARKLE_NS}}}releaseNotesLink").text = release_url
    ET.SubElement(
        item,
        "enclosure",
        {
            "url": download_url,
            "length": str(length),
            "type": "application/octet-stream",
            f"{{{SPARKLE_NS}}}edSignature": ed_signature,
        },
    )

    ET.indent(rss, space="  ")
    return b'<?xml version="1.0" encoding="utf-8"?>\n' + ET.tostring(rss, encoding="utf-8") + b"\n"


def main(argv: list[str] | None = None) -> int:
    root = Path(__file__).resolve().parent.parent
    parser = argparse.ArgumentParser(description="Generate and verify Sparkle 2.0 appcast.xml for Tonus")
    parser.add_argument("--zip", required=True, type=Path, help="Path to signed release archive ZIP")
    parser.add_argument("--version", required=True, help="Marketing version (e.g. 1.0.0)")
    parser.add_argument("--build-number", required=True, help="Bundle build number (e.g. 1)")
    parser.add_argument("--signature-file", type=Path, help="Output file from Sparkle sign_update")
    parser.add_argument("--ed-signature", help="Raw base64 EdDSA signature (alternative to --signature-file)")
    parser.add_argument("--length", type=int, help="Declared byte length (required with --ed-signature)")
    parser.add_argument("--public-key", help="Base64 Ed25519 public key (defaults to Info-Direct.plist SUPublicEDKey)")
    parser.add_argument("--info-plist", type=Path, default=root / "apple/macOS/Info-Direct.plist")
    parser.add_argument("--repo", default="xiaolai/tonus")
    parser.add_argument("--pub-date", help="Optional RFC 2822 GMT pubDate override")
    parser.add_argument("--output", type=Path, default=root / "updates/appcast.xml")
    parser.add_argument("--verify-only", action="store_true", help="Verify signature and length without writing output")
    args = parser.parse_args(argv)

    if not args.zip.is_file():
        print(f"FAIL: Archive not found: {args.zip}", file=sys.stderr)
        return 1

    if args.signature_file:
        if not args.signature_file.is_file():
            print(f"FAIL: Signature file not found: {args.signature_file}", file=sys.stderr)
            return 1
        ed_sig, declared_len = parse_sign_update_output(args.signature_file.read_text(encoding="utf-8"))
    elif args.ed_signature and args.length is not None:
        ed_sig, declared_len = args.ed_signature.strip(), args.length
    else:
        print("FAIL: Provide --signature-file or both --ed-signature and --length", file=sys.stderr)
        return 2

    actual_len = args.zip.stat().st_size
    if declared_len != actual_len:
        print(
            f"FAIL: Declared length {declared_len} does not match actual archive size {actual_len}",
            file=sys.stderr,
        )
        return 1

    try:
        pubkey_b64 = load_public_key_b64(args.public_key, args.info_plist)
        verify_ed25519_signature(args.zip, ed_sig, pubkey_b64)
    except ValueError as exc:
        print(f"FAIL: {exc}", file=sys.stderr)
        return 1

    if args.verify_only:
        print(f"OK: Verified Ed25519 signature for {args.zip.name} ({actual_len} bytes)")
        return 0

    xml_bytes = build_appcast_xml(
        repo=args.repo,
        version=args.version,
        build_number=args.build_number,
        archive_name=args.zip.name,
        length=actual_len,
        ed_signature=ed_sig,
        pub_date=args.pub_date,
    )
    args.output.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp_name = tempfile.mkstemp(prefix=".appcast-", suffix=".xml", dir=str(args.output.parent))
    try:
        with os.fdopen(fd, "wb") as fh:
            fh.write(xml_bytes)
        os.replace(tmp_name, args.output)
    except Exception:
        if os.path.exists(tmp_name):
            os.unlink(tmp_name)
        raise

    print(f"OK: Verified Ed25519 signature and wrote {args.output} ({actual_len} bytes)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
