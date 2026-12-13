"""화면 시험 공통 도우미(#74): 기다리기와 닫기를 한 곳에 둔다. 시험이 아니라 시험이 쓰는 도구다.

뒤에서 도는 작업(요청·되돌리기·목록 채우기·로그인 확인)은 processEvents 횟수가 아니라 시간으로 기다린다.
횟수로만 기다리면 느린 CI 에서 작업 중에 창을 닫아 '작업 중' 안내 창(모달)이 떠 시험이 멈췄다(#54·#67, RULES.md 규칙 8).
"""
import time

from PySide6.QtWidgets import QApplication


def idle(cond=lambda: False, seconds=15):
    """cond() 가 참이 될 때까지(최대 seconds 초) 화면 이벤트를 돌린다. 끝난 뒤 cond() 를 돌려준다."""
    app = QApplication.instance()
    end = time.monotonic() + seconds
    while not cond() and time.monotonic() < end:
        app.processEvents()
        time.sleep(0.01)
    app.processEvents()
    return cond()


def settle(seconds=0.3):
    """늦게 오는 신호·타이머를 처리하도록 seconds 초 동안 화면 이벤트를 돌린다."""
    idle(lambda: False, seconds)


def close(w, seconds=15):
    """작업이 끝난 뒤 닫는다. 닫을 때 작업 중이면 '작업 중' 모달이 떠서 시험이 멈추니,
    시간이 다 돼도 끝나지 않으면 닫지 않고 바로 실패한다(규칙 8)."""
    if not idle(lambda: not w.busy, seconds):
        raise AssertionError("작업이 끝나지 않았어요. 지금 닫으면 '작업 중' 창이 떠 시험이 멈춰요(#67)")
    w.close()
