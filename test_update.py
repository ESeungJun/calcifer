"""새 버전 확인(#42)."""
import unittest
from unittest.mock import patch

import update

PAGE = "https://github.com/ESeungJun/moru/releases/tag/v1.1.0"


def release(tag="v1.1.0", **extra):
    base = "https://github.com/ESeungJun/moru/releases/download/" + tag + "/"
    names = [f"Moru-{tag[1:]}-mac-apple-silicon.dmg", f"Moru-{tag[1:]}-mac-intel.dmg",
             f"Moru-{tag[1:]}-windows.zip", "SHA256SUMS"]
    data = {"tag_name": tag, "html_url": PAGE, "draft": False, "prerelease": False,
            "assets": [{"name": n, "browser_download_url": base + n} for n in names]}
    data.update(extra)
    return data


class Update(unittest.TestCase):
    def test_newer_release(self):
        """1.0.0 앱이 1.1.0 응답을 받으면 새 버전과 내 기종 파일 주소가 나와요."""
        got = update.pick(release(), "1.0.0", "darwin", "arm64")
        self.assertEqual(got.version, "1.1.0")
        self.assertTrue(got.url.endswith("Moru-1.1.0-mac-apple-silicon.dmg"))

    def test_fixed_names(self):
        """1.1.0 부터 파일 이름에 버전이 없어도(#56) 지금 앱이 내 기종 파일을 골라요."""
        base = "https://github.com/ESeungJun/moru/releases/download/v1.1.0/"
        names = ["Moru-mac-apple-silicon.dmg", "Moru-mac-intel.dmg", "Moru-windows.zip", "SHA256SUMS"]
        data = release(assets=[{"name": n, "browser_download_url": base + n} for n in names])
        for (system, machine), name in {("darwin", "arm64"): names[0], ("darwin", "x86_64"): names[1],
                                        ("win32", "AMD64"): names[2]}.items():
            self.assertEqual(update.pick(data, "1.0.0", system, machine).url, base + name)

    def test_pick_per_platform(self):
        """맥 Apple 칩·Intel·Windows 에서 맞는 파일을 고르고, 모르는 OS 는 릴리스 페이지예요."""
        cases = {("darwin", "arm64"): "-mac-apple-silicon.dmg", ("darwin", "x86_64"): "-mac-intel.dmg",
                 ("win32", "AMD64"): "-windows.zip"}
        for (system, machine), end in cases.items():
            self.assertTrue(update.pick(release(), "1.0.0", system, machine).url.endswith(end), system)
        self.assertEqual(update.pick(release(), "1.0.0", "linux", "x86_64").url, PAGE)

    def test_nothing_when_not_newer(self):
        """같은 버전·더 낮은 버전·초안·미리 보기·깨진 응답이면 아무것도 없어요."""
        for data in (release("v1.0.0"), release("v0.9.9"), release(draft=True), release(prerelease=True),
                     None, [], {"tag_name": "v1.1"}, {"tag_name": "latest"}, release(tag_name=None),
                     release(html_url=None)):
            self.assertIsNone(update.pick(data, "1.0.0", "darwin", "arm64"), data)

    def test_only_this_repo_urls(self):
        """다른 곳을 가리키는 주소는 열지 않아요."""
        self.assertIsNone(update.pick(release(html_url="https://evil.example/x"), "1.0.0", "darwin", "arm64"))
        bad = release()
        for a in bad["assets"]:
            a["browser_download_url"] = "https://evil.example/" + a["name"]
        self.assertEqual(update.pick(bad, "1.0.0", "darwin", "arm64").url, PAGE)

    def test_tricky_urls(self):
        """앞부분만 이 저장소처럼 보이는 주소는 열지 않아요(#75): '..'·인코딩한 점·역슬래시·사용자 정보·포트·http·다른 호스트."""
        base = "https://github.com/ESeungJun/moru/"
        tricky = [base + "../../evil/r/Moru-mac-intel.dmg",
                  base + "releases/download/v1.1.0/../../../../evil/Moru-mac-intel.dmg",
                  base + "releases/%2e%2e/%2E%2E/evil/Moru-mac-intel.dmg",
                  base + "releases\\..\\evil/Moru-mac-intel.dmg",
                  "https://github.com@evil.example/ESeungJun/moru/releases/Moru-mac-intel.dmg",
                  "https://github.com:8443/ESeungJun/moru/releases/download/v1.1.0/Moru-mac-intel.dmg",
                  "http://github.com/ESeungJun/moru/releases/download/v1.1.0/Moru-mac-intel.dmg",
                  "https://github.com.evil.example/ESeungJun/moru/releases/download/v1.1.0/Moru-mac-intel.dmg",
                  "https://github.com/ESeungJun/moru-evil/releases/download/v1.1.0/Moru-mac-intel.dmg",
                  "https://github.com/ESeungJun/moru/issues/../releases/download/v1.1.0/Moru-mac-intel.dmg",
                  "https://github.com/ESeungJun/moru/releases/download/v1.1.0/Moru-mac-intel.dmg#x\n"]
        for url in tricky:
            data = release(assets=[{"name": "Moru-mac-intel.dmg", "browser_download_url": url}])
            self.assertEqual(update.pick(data, "1.0.0", "darwin", "x86_64").url, PAGE, url)
            self.assertIsNone(update.pick(release(html_url=url), "1.0.0", "darwin", "x86_64"), url)
        ok = "https://github.com/ESeungJun/moru/releases/download/v1.1.0/Moru-mac-intel.dmg"
        data = release(assets=[{"name": "Moru-mac-intel.dmg", "browser_download_url": ok}])
        self.assertEqual(update.pick(data, "1.0.0", "darwin", "x86_64").url, ok)

    def test_odd_assets(self):
        """assets 가 목록이 아니어도 예외 없이 릴리스 페이지로 가요(작업 스레드가 조용히 죽지 않게)."""
        for odd in (5, "x", {"a": 1}, [5, None]):
            self.assertEqual(update.pick(release(assets=odd), "1.0.0", "darwin", "arm64").url, PAGE)

    def test_version_compare(self):
        self.assertTrue(update.newer("v1.10.0", "1.9.9"))
        self.assertFalse(update.newer("v1.0.0", "1.0.0"))
        self.assertFalse(update.newer("abc", "1.0.0"))

    def test_due(self):
        self.assertTrue(update.due(None, 100))
        self.assertFalse(update.due(100, 100 + 3600))
        self.assertTrue(update.due(100, 100 + update.INTERVAL))
        self.assertTrue(update.due(1000, 10))  # 시계가 거꾸로 갔으면 다시 확인

    def test_fetch_failure_is_none(self):
        """연결 실패·비공개 저장소(404)·깨진 응답이면 None 이에요."""
        import urllib.error
        with patch("urllib.request.urlopen", side_effect=urllib.error.URLError("없음")):
            self.assertIsNone(update.fetch())
        with patch("urllib.request.urlopen", side_effect=urllib.error.HTTPError(update.LATEST, 404, "", {}, None)):
            self.assertIsNone(update.fetch())
        self.assertIsNone(update.check("1.0.0", get=lambda: None))


if __name__ == "__main__":
    unittest.main()
