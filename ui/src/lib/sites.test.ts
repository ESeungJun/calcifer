import { expect, test } from "vitest";
import { siteOrigin } from "./sites";

test("사이트 주소를 https://host 꼴로 맞추고 이상한 것은 받지 않는다(이슈 148)", () => {
  expect(siteOrigin("Naver.com/news?q=1")).toBe("https://naver.com");
  expect(siteOrigin("http://localhost:3000/")).toBe("http://localhost:3000");
  expect(siteOrigin("file:///etc/passwd")).toBeNull();
  expect(siteOrigin("javascript:alert(1)")).toBeNull();
  expect(siteOrigin("https://user@evil.com")).toBeNull();
  expect(siteOrigin("가게")).toBeNull();
});
