"""대화상자 높이 맞춤(#62·#73). 화면 모듈.

Qt 가 정하는 창 최소 높이는 줄바꿈 글자(QLabel wordWrap 등)가 실제 폭에서 몇 줄이 되는지 셈하지 않는다.
그래서 창이 그 높이보다 낮으면 칸끼리 겹쳐 아래 칸이 가려진다(#62: 도구 연결 카드가 안내 문구에 덮임).
FitDialog 는 창이 뜨거나 크기가 바뀔 때마다 지금 폭에서 필요한 높이를 창 최소 높이로 둔다.
창 크기를 직접 바꾸지(resize) 않는다: 그러면 사용자가 창을 줄일 때마다 되튄다(#71). 최소 높이만 두면 Qt 가 막는다.
내용 맞춤 크기(QLayout.SetFixedSize)로 띄우는 창은 Qt 가 이미 같은 높이를 쓰므로 이어받지 않아도 된다(settingsbox).
"""
from PySide6.QtCore import QEvent
from PySide6.QtWidgets import QDialog


def tall(layout, width):
    """줄바꿈 글자가 든 레이아웃이 그 폭에서 필요한 높이. 폭을 모르거나 셈할 수 없으면 0."""
    if layout is None or width <= 0 or not layout.hasHeightForWidth():
        return 0
    return max(layout.totalHeightForWidth(width), 0)


class FitDialog(QDialog):
    """줄바꿈 글자가 지금 폭에서 필요한 높이를 창 최소 높이로 두는 대화상자.

    이어받는 창이 고칠 곳은 두 군데뿐이다.
    - measure(): 높이를 재기 전에 안쪽 칸(스크롤 영역 안 내용 등)의 높이를 지금 폭으로 다시 맞춘다.
    - squeeze(over): 필요한 높이가 화면보다 over 만큼 크면 줄일 곳을 줄이고 True 를 돌려준다(예: 스크롤 영역 최소 높이).
    """

    def measure(self):
        pass

    def squeeze(self, over):
        return False

    def fit_height(self):
        try:
            self.measure()
            need = tall(self.layout(), self.width())
            if not need:
                return
            room = self.screen().availableGeometry().height() if self.screen() else need
            if need > room and self.squeeze(need - room):
                need = tall(self.layout(), self.width()) or need
            floor = min(need, room)
            if self.minimumHeight() != floor:
                self.setMinimumHeight(floor)  # 지금 창이 더 낮으면 Qt 가 이 높이까지 키운다
        except RuntimeError:
            pass  # 창이 이미 지워졌다(늦게 온 타이머)

    def showEvent(self, event):
        super().showEvent(event)
        self.fit_height()

    def resizeEvent(self, event):
        super().resizeEvent(event)
        self.fit_height()  # 폭이 바뀌면 줄바꿈 글자 높이도 바뀐다

    def event(self, event):
        done = super().event(event)
        if event.type() == QEvent.LayoutRequest and self.isVisible():
            self.fit_height()  # 창 크기는 그대로인데 내용이 바뀌었다(목록 다시 읽기·글 바뀜)
        return done
