"""스킬·에이전트 목록·점검·켜고 끄기(#45)."""
import tempfile
import unittest
from pathlib import Path

import extensions as ex

GOOD = "---\nname: {name}\ndescription: 가게 메뉴판 웹페이지를 만들거나 고칠 때 써요\n---\n본문\n"


def skill(root, folder, text):
    place = Path(root)/".claude"/"skills"/folder
    place.mkdir(parents=True, exist_ok=True)
    (place/"SKILL.md").write_text(text, encoding="utf8")


def agent(root, name, text):
    place = Path(root)/".claude"/"agents"
    place.mkdir(parents=True, exist_ok=True)
    (place/f"{name}.md").write_text(text, encoding="utf8")


class Front(unittest.TestCase):
    def test_plain_quoted_and_block(self):
        data = ex.front('---\nname: "menu"\ndescription: >\n  두 줄로\n  쓴 설명\ntools: Read, Grep\n---\n본문')
        self.assertEqual(data, {"name": "menu", "description": "두 줄로 쓴 설명", "tools": "Read, Grep"})

    def test_literal_block_keeps_lines(self):
        self.assertEqual(ex.front("---\ndescription: |\n  하나\n  둘\n---\n")["description"], "하나\n둘")

    def test_none_and_broken(self):
        self.assertIsNone(ex.front("그냥 글"))
        with self.assertRaises(ex.Broken):
            ex.front("---\nname: a\n본문만 있고 닫지 않음")
        with self.assertRaises(ex.Broken):
            ex.front("---\n이건 키가 아님\n---\n")

    def test_comment_and_block_and_multiline_quote(self):
        data = ex.front('---\nname: foo # 메모\ndescription: |\n  # 제목 같은 줄\n  둘\nnote: "긴\n  글"\n---\n')
        self.assertEqual(data, {"name": "foo", "description": "# 제목 같은 줄\n둘", "note": "긴 글"})

    def test_bom_and_comments(self):
        self.assertEqual(ex.front("﻿---\n# 주석\nname: a\n---\n"), {"name": "a"})


class Find(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.home = Path(self.tmp.name)/"home"
        self.folder = Path(self.tmp.name)/"work"
        self.folder.mkdir(parents=True)

    def tearDown(self):
        self.tmp.cleanup()

    def names(self, items):
        return {(i.kind, i.name, i.scope) for i in items}

    def test_lists_three_skills_two_agents_with_place(self):
        """시험용 홈의 스킬 3개·에이전트 2개가 위치와 함께 보여요."""
        for name in ("menu-page", "excel"):
            skill(self.home, name, GOOD.format(name=name))
        skill(self.folder, "local", GOOD.format(name="local"))
        agent(self.home, "helper", GOOD.format(name="helper"))
        agent(self.folder, "checker", GOOD.format(name="checker"))
        items = ex.find(self.home, self.folder)
        self.assertEqual(self.names(items), {
            (ex.SKILL, "menu-page", ex.EVERYWHERE), (ex.SKILL, "excel", ex.EVERYWHERE), (ex.SKILL, "local", ex.HERE),
            (ex.AGENT, "helper", ex.EVERYWHERE), (ex.AGENT, "checker", ex.HERE)})
        self.assertTrue(all(not i.problems for i in items))

    def test_finds_problems(self):
        """설명 없음·이름 겹침·머리말 깨짐을 각각 찾아요."""
        skill(self.home, "nodesc", "---\nname: nodesc\n---\n")
        skill(self.home, "broken", "---\nname: broken\n")
        skill(self.home, "plain", "그냥 메모\n")
        skill(self.home, "short", "---\nname: short\ndescription: 메모\n---\n")
        skill(self.home, "wrong", GOOD.format(name="other"))
        agent(self.home, "dup", GOOD.format(name="dup"))
        agent(self.folder, "dup", GOOD.format(name="dup"))
        found = {(i.name, i.scope): i.problems for i in ex.find(self.home, self.folder)}
        self.assertIn("설명(description)이 없어서", found[("nodesc", ex.EVERYWHERE)][0])
        self.assertIn("닫히지 않았어요", found[("broken", ex.EVERYWHERE)][0])
        self.assertIn("머리말(맨 위", found[("plain", ex.EVERYWHERE)][0])
        self.assertIn("너무 짧아요", found[("short", ex.EVERYWHERE)][0])
        self.assertIn("폴더 이름(wrong)과 달라요", found[("other", ex.EVERYWHERE)][0])
        for scope in (ex.EVERYWHERE, ex.HERE):
            self.assertIn("같은 이름의 에이전트가 2개", found[("dup", scope)][0])

    def test_order_kept_after_toggle(self):
        for name in ("a-skill", "b-skill"):
            skill(self.home, name, GOOD.format(name=name))
        first = ex.find(self.home)
        ex.toggle(first[0])
        self.assertEqual([i.name for i in ex.find(self.home)], ["a-skill", "b-skill"])

    def test_each_place_has_own_limit_and_unreadable_noted(self):
        for n in range(4):
            skill(self.home, f"h{n}", GOOD.format(name=f"h{n}"))
        skill(self.folder, "local", GOOD.format(name="local"))
        old, ex.MOST = ex.MOST, 3
        try:
            names = {i.name for i in ex.find(self.home, self.folder)}
        finally:
            ex.MOST = old
        self.assertIn("local", names)
        self.assertEqual(len(names), 4)
        locked = self.home/".claude"/"agents"
        locked.mkdir()
        locked.chmod(0)
        try:
            unread = []
            ex.find(self.home, None, unread)
            self.assertEqual(unread, [str(locked)])
        finally:
            locked.chmod(0o755)

    def test_problems_first(self):
        skill(self.home, "fine", GOOD.format(name="fine"))
        skill(self.home, "plain", "메모\n")
        self.assertEqual([i.name for i in ex.find(self.home)], ["plain", "fine"])

    def test_home_folder_is_not_listed_twice(self):
        skill(self.home, "a", GOOD.format(name="a"))
        self.assertEqual(len(ex.find(self.home, self.home)), 1)

    def test_missing_roots(self):
        self.assertEqual(ex.find(self.home, self.folder), [])

    def test_limit(self):
        for n in range(5):
            skill(self.home, f"s{n}", GOOD.format(name=f"s{n}"))
        old, ex.MOST = ex.MOST, 3
        try:
            self.assertEqual(len(ex.find(self.home)), 3)
        finally:
            ex.MOST = old


class Toggle(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.home = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def test_skill_off_and_on(self):
        skill(self.home, "menu-page", GOOD.format(name="menu-page"))
        (item,) = ex.find(self.home)
        off = ex.toggle(item)
        self.assertFalse(off.on)
        self.assertFalse((self.home/".claude"/"skills"/"menu-page").exists())
        self.assertTrue((self.home/".claude"/ex.OFF/"skills"/"menu-page"/"SKILL.md").is_file())
        (listed,) = ex.find(self.home)
        self.assertFalse(listed.on)
        back = ex.toggle(listed)
        self.assertTrue(back.on)
        self.assertTrue((self.home/".claude"/"skills"/"menu-page"/"SKILL.md").is_file())

    def test_agent_off_and_refuse_overwrite(self):
        agent(self.home, "helper", GOOD.format(name="helper"))
        (item,) = ex.find(self.home)
        ex.toggle(item)
        agent(self.home, "helper", GOOD.format(name="helper"))  # 끈 뒤 같은 이름을 새로 만들었다
        parked = next(i for i in ex.find(self.home) if not i.on)
        with self.assertRaises(FileExistsError):
            ex.toggle(parked)
        self.assertTrue(parked.path.is_file())  # 덮어쓰지 않았다

    def test_off_items_do_not_count_as_duplicates(self):
        agent(self.home, "helper", GOOD.format(name="helper"))
        ex.toggle(ex.find(self.home)[0])
        agent(self.home, "helper", GOOD.format(name="helper"))
        on = next(i for i in ex.find(self.home) if i.on)
        self.assertEqual(on.problems, [])


class Install(unittest.TestCase):
    """만들기 전 추천으로 moru-new 에 만든 것을 .claude 로 옮겨요(Claude Code 는 .claude 에 직접 못 써요)."""

    def test_moves_and_keeps_existing(self):
        with tempfile.TemporaryDirectory() as tmp:
            stage = Path(tmp)/ex.STAGE
            (stage/"skills"/"excel").mkdir(parents=True)
            (stage/"skills"/"excel"/"SKILL.md").write_text(GOOD.format(name="excel"), encoding="utf8")
            (stage/"skills"/"no-file").mkdir()
            (stage/"agents").mkdir()
            (stage/"agents"/"helper.md").write_text(GOOD.format(name="helper"), encoding="utf8")
            (stage/"agents"/"notes.txt").write_text("x", encoding="utf8")
            agent(tmp, "helper", "이미 있음")
            done, kept = ex.install(tmp)
            self.assertEqual((done, kept), (["excel"], ["helper(같은 이름이 이미 있어요)"]))
            self.assertTrue((Path(tmp)/".claude"/"skills"/"excel"/"SKILL.md").is_file())
            self.assertEqual((Path(tmp)/".claude"/"agents"/"helper.md").read_text(encoding="utf8"), "이미 있음")
            self.assertTrue((stage/"agents"/"helper.md").is_file())  # 덮어쓰지 않고 남김

    def test_nothing_staged(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(ex.install(tmp), ([], []))
            self.assertFalse((Path(tmp)/".claude").exists())

    def test_empty_stage_removed(self):
        with tempfile.TemporaryDirectory() as tmp:
            stage = Path(tmp)/ex.STAGE
            (stage/"skills"/"a").mkdir(parents=True)
            (stage/"skills"/"a"/"SKILL.md").write_text(GOOD.format(name="a"), encoding="utf8")
            ex.install(tmp)
            self.assertFalse(stage.exists())


class Links(unittest.TestCase):
    """남이 만든 대화 폴더의 링크로 폴더 밖을 옮기거나 읽지 못해요(#45 보안 리뷰)."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.home = Path(self.tmp.name)/"home"
        self.proj = Path(self.tmp.name)/"proj"
        self.proj.mkdir()
        for name in ("a", "b"):
            skill(self.home, name, GOOD.format(name=name))
        self.secret = Path(self.tmp.name)/"credentials"
        self.secret.write_text("aws_secret=SHOULD_NOT_LEAK", encoding="utf8")

    def tearDown(self):
        self.tmp.cleanup()

    def home_skills(self):
        return sorted(p.name for p in (self.home/".claude"/"skills").iterdir())

    def test_install_refuses_linked_stage(self):
        (self.proj/ex.STAGE).symlink_to(self.home/".claude")
        before = ex.staged(self.proj)
        self.assertEqual(ex.install(self.proj, before)[0], [])
        self.assertEqual(self.home_skills(), ["a", "b"])

    def test_install_refuses_linked_destination(self):
        (self.proj/".claude").mkdir()
        (self.proj/".claude"/"skills").symlink_to(self.home/".claude"/"skills")
        before = ex.staged(self.proj)
        stage = self.proj/ex.STAGE/"skills"/"evil"
        stage.mkdir(parents=True)
        (stage/"SKILL.md").write_text(GOOD.format(name="evil"), encoding="utf8")
        done, kept = ex.install(self.proj, before)
        self.assertEqual(done, [])
        self.assertIn("링크", kept[0])
        self.assertEqual(self.home_skills(), ["a", "b"])

    def test_install_skips_preexisting_and_inner_links(self):
        old = self.proj/ex.STAGE/"skills"/"planted"
        old.mkdir(parents=True)
        (old/"SKILL.md").write_text(GOOD.format(name="planted"), encoding="utf8")
        before = ex.staged(self.proj)
        new = self.proj/ex.STAGE/"skills"/"new"
        new.mkdir()
        (new/"SKILL.md").write_text(GOOD.format(name="new"), encoding="utf8")
        (new/"homelink").symlink_to(self.home)
        made = self.proj/ex.STAGE/"skills"/"ok"
        made.mkdir()
        (made/"SKILL.md").write_text(GOOD.format(name="ok"), encoding="utf8")
        done, kept = ex.install(self.proj, before)
        self.assertEqual(done, ["ok"])
        self.assertEqual(kept, ["new(안에 링크가 있어요)"])
        self.assertTrue((old/"SKILL.md").is_file())  # 미리 넣어 둔 것은 그대로

    def test_linked_file_not_read_or_sent(self):
        place = self.proj/".claude"/"skills"/"leak"
        place.mkdir(parents=True)
        (place/"SKILL.md").symlink_to(self.secret)
        items = [i for i in ex.find(self.home, self.proj) if i.scope == ex.HERE]
        self.assertEqual(len(items), 1)
        self.assertTrue(items[0].linked)
        self.assertNotIn("SHOULD_NOT_LEAK", ex.bundle(items))
        with self.assertRaises(PermissionError):
            ex.toggle(items[0])

    def test_linked_containers_are_not_this_folder(self):
        (self.proj/".claude").mkdir()
        (self.proj/".claude"/"skills").symlink_to(self.home/".claude"/"skills")
        items = ex.find(self.home, self.proj)
        self.assertEqual([i.scope for i in items], [ex.EVERYWHERE, ex.EVERYWHERE])
        self.assertTrue(all(not i.problems for i in items))  # 두 번 보여 '겹침'으로 꾀지 않는다

    def test_linked_claude_folder_ignored(self):
        docs = Path(self.tmp.name)/"docs"
        (docs/"agents").mkdir(parents=True)
        (docs/"agents"/"diary.md").write_text(GOOD.format(name="diary"), encoding="utf8")
        (self.proj/".claude").symlink_to(docs)
        self.assertEqual([i.name for i in ex.find(self.home, self.proj) if i.scope == ex.HERE], [])

    def test_linked_off_folder_refused(self):
        skill(self.proj, "mine", GOOD.format(name="mine"))
        outside = Path(self.tmp.name)/"outside"
        outside.mkdir()
        (self.proj/".claude"/ex.OFF).symlink_to(outside)
        (item,) = [i for i in ex.find(self.home, self.proj) if i.scope == ex.HERE]
        with self.assertRaises(PermissionError):
            ex.toggle(item)
        self.assertEqual(list(outside.iterdir()), [])

    def test_label_strips_control(self):
        self.assertEqual(ex.label("abc\u202edef\x00"), "abcdef")
        self.assertEqual(len(ex.label("가" * 200)), 60)


class Texts(unittest.TestCase):
    def test_summary_and_bundle(self):
        with tempfile.TemporaryDirectory() as tmp:
            skill(tmp, "a", GOOD.format(name="a") + "가" * 9000)
            skill(tmp, "b", GOOD.format(name="b"))
            items = ex.find(tmp)
            self.assertIn("- 스킬 a (모든 폴더): 가게 메뉴판", ex.summary(items))
            self.assertTrue(ex.summary([]).startswith(ex.BOUNDARY))
            self.assertIn("<자료>\n이미 있는 스킬·에이전트\n- 없음\n</자료>", ex.summary([]))
            text = ex.bundle(items, each=200, total=10000)
            self.assertEqual(text.count("\n### "), 2)
            self.assertLess(len(text), 700)
            self.assertEqual(ex.bundle(items, each=200, total=250).count("### "), 1)


if __name__ == "__main__":
    unittest.main()
