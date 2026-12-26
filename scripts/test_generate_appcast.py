#!/usr/bin/env python3
"""Unit tests for scripts/generate_appcast.py (valid, tampered sig, tampered zip, length mismatch)."""
from __future__ import annotations

import base64
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from xml.etree import ElementTree as ET

from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

SCRIPT = Path(__file__).resolve().parent / "generate_appcast.py"
SPARKLE_NS = "{http://www.andymatuschak.org/xml-namespaces/sparkle}"


class GenerateAppcastTests(unittest.TestCase):
    def _make_signed_fixture(self, td: Path) -> tuple[Path, Path, str, bytes]:
        priv = Ed25519PrivateKey.generate()
        pub_raw = priv.public_key().public_bytes(
            encoding=serialization.Encoding.Raw,
            format=serialization.PublicFormat.Raw,
        )
        pub_b64 = base64.b64encode(pub_raw).decode("ascii")
        archive = td / "Tonus-1.0.0.zip"
        payload = b"tonus-release-archive-bytes-test"
        archive.write_bytes(payload)
        sig_raw = priv.sign(payload)
        sig_b64 = base64.b64encode(sig_raw).decode("ascii")
        sig_file = td / "sparkle-signature.txt"
        sig_file.write_text(
            f'sparkle:edSignature="{sig_b64}" length="{len(payload)}"\n',
            encoding="utf-8",
        )
        return archive, sig_file, pub_b64, sig_raw

    def test_valid_signature_writes_appcast_xml(self) -> None:
        with tempfile.TemporaryDirectory() as td_str:
            td = Path(td_str)
            archive, sig_file, pub_b64, _ = self._make_signed_fixture(td)
            out = td / "appcast.xml"
            res = subprocess.run(
                [
                    sys.executable, str(SCRIPT),
                    "--zip", str(archive),
                    "--version", "1.0.0",
                    "--build-number", "1",
                    "--signature-file", str(sig_file),
                    "--public-key", pub_b64,
                    "--output", str(out),
                ],
                capture_output=True,
                text=True,
            )
            self.assertEqual(res.returncode, 0, res.stderr)
            root = ET.fromstring(out.read_bytes())
            item = root.find("./channel/item")
            self.assertIsNotNone(item)
            self.assertEqual(item.findtext(f"{SPARKLE_NS}shortVersionString"), "1.0.0")
            self.assertEqual(item.findtext(f"{SPARKLE_NS}version"), "1")
            enclosure = item.find("enclosure")
            self.assertIsNotNone(enclosure)
            self.assertEqual(enclosure.attrib["length"], str(archive.stat().st_size))
            self.assertTrue(enclosure.attrib["url"].endswith("/v1.0.0/Tonus-1.0.0.zip"))
            self.assertTrue(enclosure.attrib[f"{SPARKLE_NS}edSignature"])

    def test_rejects_tampered_signature(self) -> None:
        with tempfile.TemporaryDirectory() as td_str:
            td = Path(td_str)
            archive, sig_file, pub_b64, sig_raw = self._make_signed_fixture(td)
            bad_sig = bytearray(sig_raw)
            bad_sig[0] ^= 0xFF
            bad_sig_b64 = base64.b64encode(bytes(bad_sig)).decode("ascii")
            sig_file.write_text(
                f'sparkle:edSignature="{bad_sig_b64}" length="{archive.stat().st_size}"\n',
                encoding="utf-8",
            )
            out = td / "appcast.xml"
            res = subprocess.run(
                [
                    sys.executable, str(SCRIPT),
                    "--zip", str(archive),
                    "--version", "1.0.0",
                    "--build-number", "1",
                    "--signature-file", str(sig_file),
                    "--public-key", pub_b64,
                    "--output", str(out),
                ],
                capture_output=True,
                text=True,
            )
            self.assertNotEqual(res.returncode, 0)
            self.assertFalse(out.exists())

    def test_rejects_tampered_archive(self) -> None:
        with tempfile.TemporaryDirectory() as td_str:
            td = Path(td_str)
            archive, sig_file, pub_b64, _ = self._make_signed_fixture(td)
            # Same byte length, altered content.
            archive.write_bytes(b"Xonus-release-archive-bytes-test")
            out = td / "appcast.xml"
            res = subprocess.run(
                [
                    sys.executable, str(SCRIPT),
                    "--zip", str(archive),
                    "--version", "1.0.0",
                    "--build-number", "1",
                    "--signature-file", str(sig_file),
                    "--public-key", pub_b64,
                    "--output", str(out),
                ],
                capture_output=True,
                text=True,
            )
            self.assertNotEqual(res.returncode, 0)
            self.assertFalse(out.exists())

    def test_rejects_length_mismatch(self) -> None:
        with tempfile.TemporaryDirectory() as td_str:
            td = Path(td_str)
            archive, sig_file, pub_b64, _ = self._make_signed_fixture(td)
            archive.write_bytes(archive.read_bytes() + b"!")
            out = td / "appcast.xml"
            res = subprocess.run(
                [
                    sys.executable, str(SCRIPT),
                    "--zip", str(archive),
                    "--version", "1.0.0",
                    "--build-number", "1",
                    "--signature-file", str(sig_file),
                    "--public-key", pub_b64,
                    "--output", str(out),
                ],
                capture_output=True,
                text=True,
            )
            self.assertNotEqual(res.returncode, 0)
            self.assertFalse(out.exists())


if __name__ == "__main__":
    unittest.main()
