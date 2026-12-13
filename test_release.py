"""릴리스 준비물(#39): 버전 모양, 워크플로·스크립트가 version.py 를 쓰는지."""
import re
import unittest
from pathlib import Path

import version

ROOT = Path(__file__).parent


class Release(unittest.TestCase):
    def test_version_shape(self):
        """버전은 X.Y.Z(태그 v<버전>, Info.plist 에 그대로 들어감)."""
        self.assertRegex(version.VERSION, r"^\d+\.\d+\.\d+$")

    def test_tag_must_match_version(self):
        """태그 버전과 version.py 가 다르면 릴리스가 멈춰요: 워크플로에 비교 단계가 있어요."""
        flow = (ROOT/".github/workflows/release.yml").read_text(encoding="utf8")
        self.assertIn("import version; print(version.VERSION)", flow)
        self.assertRegex(flow, r'"\$REF_NAME" != "v\$version"')
        self.assertIn("scripts/release/mac.sh", flow)

    def test_mac_script_signs_for_notarization(self):
        """맥 스크립트: 강화 런타임·타임스탬프로 서명하고, 공증이 Accepted 가 아니면 멈춰요."""
        script = (ROOT/"scripts/release/mac.sh").read_text(encoding="utf8")
        self.assertIn("--options runtime --timestamp", script)
        self.assertIn('"Accepted"', script)
        self.assertIn("CFBundleShortVersionString", script)
        plist = (ROOT/"packaging/entitlements.plist").read_text(encoding="utf8")
        self.assertNotIn("<!--", plist)  # 애플 파서가 주석을 받지 않아 서명이 실패했다(2026-12-12)

    def test_fixed_download_names(self):
        """설치 파일 이름에 버전이 없어 README 의 latest/download 링크가 늘 맞아요(#56)."""
        flow = (ROOT/".github/workflows/release.yml").read_text(encoding="utf8")
        script = (ROOT/"scripts/release/mac.sh").read_text(encoding="utf8")
        self.assertIn('"Moru-windows.zip"', flow)
        self.assertIn('DMG="dist/Moru-mac-$ARCH_NAME.dmg"', script)
        for readme in ("README.md", "README.ko.md"):
            text = (ROOT/readme).read_text(encoding="utf8")
            for name in ("Moru-mac-apple-silicon.dmg", "Moru-mac-intel.dmg", "Moru-windows.zip"):
                self.assertIn("releases/latest/download/" + name, text, readme)

    def test_version_on_screen(self):
        self.assertTrue(re.search(r"version\.VERSION", (ROOT/"studio.py").read_text(encoding="utf8")))


if __name__ == "__main__":
    unittest.main()
